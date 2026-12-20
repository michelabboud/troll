// Linux integration check. Requires a built Troll binary and local Playwright Chromium.
const assert = require("node:assert/strict");
const { chromium } = require("playwright");
const { spawn, execFileSync } = require("node:child_process");
const fs = require("node:fs");
const http = require("node:http");
const { once } = require("node:events");
const base = fs.mkdtempSync(require("node:os").tmpdir() + "/troll-workspace-");
const bin = process.env.TROLL_BIN || "target/debug/troll";
const env = {
  PATH: process.env.PATH,
  HOME: base,
  XDG_CONFIG_HOME: base + "/config",
  XDG_STATE_HOME: base + "/state",
  XDG_DATA_HOME: base + "/data",
};
const run = (...args) => execFileSync(bin, args, { env, encoding: "utf8" });
async function test() {
  run("init", "--yes");
  run("app", "reserve", "atlas", "--components", "web,db:service");
  run("lease", "--project", "atlas", "--purpose", "worker", "--for", "1h");
  const requests = [];
  const web = http.createServer((req, res) => {
    requests.push([req.method, req.url]);
    res.writeHead(200, { "Content-Type": "text/html" });
    res.end();
  });
  let server, browser;
  try {
    web.listen(0, "127.0.0.1");
    await once(web, "listening");
    run(
      "claim",
      String(web.address().port),
      "--project",
      "sample",
      "--service",
      "custom",
    );
    server = spawn(bin, ["serve", "--port", "0", "--json"], { env });
    const [line] = await once(server.stderr, "data", {
      signal: AbortSignal.timeout(15000),
    });
    const url = "http://" + JSON.parse(line.toString().split("\n")[0]).addr;
    server.stderr.resume();
    browser = await chromium.launch();
    const page = await browser.newPage({
      viewport: { width: 1440, height: 960 },
    });
    page.setDefaultTimeout(10000);
    const errors = [];
    page.on("pageerror", (e) => errors.push(e.message));
    const workspace = page.locator("#workspace");
    const click = (t) =>
      workspace.getByText(t, { exact: true }).first().click();
    const app = (name) =>
      page
        .locator(".app")
        .filter({ has: page.getByRole("heading", { name, exact: true }) });
    const atlas = app("atlas");
    await page.goto(url);
    await atlas.waitFor();
    assert.equal(await atlas.locator(".chip").count(), 3);
    await click("List");
    await atlas.getByText("Park all").click();
    await page.locator("#sheet .primary").click();
    await atlas.locator(".parked").first().waitFor();
    assert.equal(await atlas.locator(".parked").count(), 3);
    await atlas.getByText("worker", { exact: true }).waitFor();
    await atlas.getByText("Reactivate").first().click();
    await page.locator("#sheet .primary").click();
    await atlas.locator(".parked").first().waitFor({ state: "detached" });
    await page.locator("#toolbar button").first().click();
    await page.getByLabel("External HTTP API").selectOption("off");
    await click("Save access");
    await click("API Off");
    await click("Close");
    assert.equal((await page.request.get(url + "/api/v1/ports")).status(), 403);
    await click("+ Add app");
    await page.fill("#field-app", "example");
    await page.fill("#field-component_1", "site");
    await page.click("#dialog-submit");
    await app("example").waitFor();
    await click("+ Lease port");
    await page.fill("#field-project", "example");
    await page.fill("#field-purpose", "temporary");
    await page.fill("#field-duration", "1h");
    await page.click("#dialog-submit");
    await app("example").getByText("temporary").waitFor();
    await page.goto(url + "/#/claims");
    await app("example").getByText("Release all").click();
    await page.locator("#sheet input").fill("example");
    await page.locator("#sheet button.danger").click();
    await app("example").waitFor({ state: "detached" });
    await page.goto(url + "/#/apps");
    await app("example").getByText("temporary").waitFor();
    await app("example").getByText("Release all").click();
    await page.locator("#sheet input").fill("example");
    await page.locator("#sheet button.danger").click();
    await app("example").waitFor({ state: "detached" });
    assert.deepEqual(requests, []);
    await app("sample").getByText("Check UI").click();
    await click("Check HTTP");
    await page.getByText(/HTML confirmed/).waitFor();
    assert.deepEqual(requests, [["HEAD", "/"]]);
    await click("Close");
    await page.getByLabel("Appearance").selectOption("graphite");
    await page.reload();
    assert.equal(await page.getByLabel("Appearance").inputValue(), "graphite");
    await page.setViewportSize({ width: 390, height: 844 });
    for (const id of [
      "apps",
      "claims",
      "leases",
      "history",
      "zones",
      "unclaimed",
      "system",
      "web",
      "tools",
      "about",
      "service",
    ]) {
      await page.goto(url + "/#/" + id);
      await workspace
        .locator('nav a[aria-current="page"][href="#/' + id + '"]')
        .waitFor();
      if (id === "tools") {
        await click("Command reference");
        await page
          .getByLabel("CLI command", { exact: true })
          .selectOption("troll parking reactivate");
        await page
          .locator("#sheet pre")
          .getByText(/--confirm-replacements/)
          .waitFor();
        await click("Close");
      }
      if (id === "service") {
        await page
          .getByRole("button", { name: /Review install|Installation options/ })
          .first()
          .click();
        await page.locator(".service-command").first().waitFor();
      }
      assert.equal(
        await page.evaluate(() => document.body.scrollWidth),
        390,
        id,
      );
    }
    await page.goto(url + "/?screen=console");
    await page.locator("#app-groups .entry").first().waitFor();
    await page.goto(url + "/docs");
    await page.locator(".opblock").first().waitFor();
    assert.equal(await page.locator(".opblock").count(), 32);
    assert.deepEqual(errors, []);
  } finally {
    await browser?.close();
    if (server && server.exitCode === null) server.kill("SIGTERM");
    web.close();
  }
}
test().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
