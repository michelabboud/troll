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

// Inject detection observations at the API boundary: no host service or port
// catalogue entry is needed to reproduce these link and badge regressions.
async function detectedLinksAndReflow(browser, url) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 }, deviceScaleFactor: 2 });
  page.setDefaultTimeout(10000);
  const longName = "frontend".repeat(15);
  const fixtures = [];
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await page.route("**/api/v1/snapshot", async (route) => {
    const response = await route.fetch();
    const json = await response.json();
    const claim = [...json.ports.apps, ...json.ports.services][0];
    const lease = json.ports.leases[0];
    assert.ok(claim && lease, "Detection fixture needs real claim and lease shapes");
    const info = { name: longName, category: "frontend", is_web: true };
    const make = (port, changes = {}) => ({
      ...claim, port, protocol: "tcp", bind: "127.0.0.1",
      project: "detection-fixture", component: "frontend-component-" + port,
      service: longName, status: "listening", listeners: [],
      web: null, service_info: info, ...changes,
    });
    const claims = [
      make(32101),
      make(32102, { web: { scheme: "https", path: "/configured" } }),
      make(32103, { protocol: "udp" }),
      make(32104, { status: "silent" }),
      make(32105, { service_info: { ...info, is_web: false } }),
      make(32106, { bind: "192.0.2.1" }),
      make(32107, { bind: "::" }),
    ];
    const detectedLease = { ...lease, port: 32108, protocol: "tcp",
      bind: "127.0.0.1", project: "detection-lease", status: "listening",
      listeners: [], service_info: info };
    const listener = { port: 32109, protocol: "tcp", bind: "0.0.0.0",
      id: "detected-browser", kind: "ours", owners: [{ name: "fixture", pid: 95 }],
      service_info: info };
    json.ports.apps = claims;
    json.ports.services = [];
    json.ports.leases = [detectedLease];
    json.ports.unregistered = [listener];
    // Keep the expected observations stable across automatic refreshes.
    fixtures.splice(0, fixtures.length,
      ...claims.map((row) => ({ row, tier: "permanent" })),
      { row: detectedLease, tier: "lease" }, { row: listener, tier: "unregistered" });
    await route.fulfill({ response, json });
  });
  try {
    const entry = ({ row, tier }) => {
      if (tier === "unregistered") return page.locator("#unregistered-socket-" + row.id);
      const bind = row.bind.replaceAll(":", "_").replaceAll(".", "-");
      return page.locator("[id=" + JSON.stringify(tier + "-port-" + row.port +
        (row.protocol === "udp" ? "-udp" : "") + "-" + bind +
        (tier === "lease" ? "-" + row.leased_at : "")) + "]");
    };
    // Browser zoom halves the CSS viewport. Device scale factor only changes
    // raster density, so use 1280 / 2 CSS pixels for the 200% desktop case.
    for (const [label, width] of [["360px", 360], ["200% desktop reflow", 640]]) {
      await page.setViewportSize({ width, height: width === 640 ? 450 : 900 });
      for (const screen of ["console", "apps", "workspace"]) {
        await page.goto(url + (screen === "workspace" ? "/#/apps" : "/?screen=" + screen));
        await page.locator(screen === "workspace" ? ".app" : ".service-badge").first().waitFor();
        for (const density of ["Cards", "List"]) {
          await page.locator(screen === "workspace" ? "#workspace" : "#density")
            .getByRole("button", { name: density, exact: true }).first().click();
          const overflow = await page.evaluate(() => ({
            viewport: document.documentElement.clientWidth,
            document: document.documentElement.scrollWidth,
            body: document.body.scrollWidth,
            badges: [...document.querySelectorAll(".service-badge")]
              .filter((badge) => badge.getClientRects().length)
              .map((badge) => ({ width: badge.getBoundingClientRect().width,
                scroll: badge.scrollWidth, client: badge.clientWidth })),
          }));
          const context = screen + " " + density + " " + label;
          assert.ok(overflow.document <= overflow.viewport + 1, context + " document overflow: " + JSON.stringify(overflow));
          assert.ok(overflow.body <= overflow.viewport + 1, context + " body overflow: " + JSON.stringify(overflow));
          for (const badge of overflow.badges) {
            assert.ok(badge.width <= width, context + " badge exceeds viewport");
            assert.ok(badge.scroll <= badge.client + 1, context + " badge text overflows");
          }
        }
      }
    }
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.goto(url + "/?screen=console");
    await page.locator(".service-badge").first().waitFor();
    await page.locator('#density [data-density="cards"]').click();
    assert.equal(fixtures.length, 9);
    await page.getByRole("button", { name: /web interfaces for detection-fixture.*Likely/ }).waitFor();
    for (const fixture of fixtures) {
      const row = entry(fixture);
      await row.waitFor();
      const port = fixture.row.port;
      const href = port === 32102 ? "https://127.0.0.1:32102/configured" :
        port === 32107 ? "http://[::1]:32107/" :
        [32101, 32108, 32109].includes(port) ? "http://127.0.0.1:" + port + "/" : null;
      const open = row.locator("a.open-link");
      assert.equal(await open.count(), href ? 1 : 0, "Classic link eligibility " + port);
      if (href) {
        assert.equal(await open.getAttribute("href"), href);
        assert.equal(/Likely/.test(await open.innerText()), port !== 32102);
        assert.equal(/Likely/.test(await open.getAttribute("aria-label")), port !== 32102);
        assert.equal(await open.getAttribute("target"), "_blank");
        assert.equal(await open.getAttribute("rel"), "noopener noreferrer");
      }
      await row.getByRole("button", { name: /^Inspect details/ }).click();
      const infoOpen = page.locator("#info-header-actions a.open-link");
      assert.equal(await infoOpen.count(), href ? 1 : 0, "Info link eligibility " + port);
      if (href) {
        assert.equal(await infoOpen.getAttribute("href"), href);
        assert.equal(/Likely/.test(await infoOpen.innerText()), port !== 32102);
      }
      await page.locator("#info-close").click();
    }
    await page.goto(url + "/#/apps");
    await page.locator("#workspace").getByRole("button", { name: "Cards", exact: true }).first().click();
    await page.locator(".app").getByRole("button", { name: /Open UIs.*Likely/ }).click();
    const chooser = page.locator("#sheet");
    await chooser.getByRole("link", { name: /Likely.*32101/ }).waitFor();
    await chooser.getByRole("link", { name: /Configured.*32102/ }).waitFor();
    await chooser.getByRole("button", { name: /Open all UIs.*Likely/ }).waitFor();
    assert.deepEqual(errors, []);
  } finally {
    await page.close();
  }
}

async function test() {
  run("init", "--yes");
  run("app", "reserve", "atlas", "--components", "web,db:service");
  run("lease", "--project", "atlas", "--purpose", "worker", "--for", "1h");
  run(
    "claim",
    "31234",
    "--project",
    "atlas",
    "--service",
    "admin",
    "--web",
    "/admin",
  );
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
    await detectedLinksAndReflow(browser, url);
    console.log("Passed 12 layout cases and detected link checks");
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
    const demoListener = (bind, id, kind) => ({
      port: kind === "system" ? 53 : 31055,
      bind,
      id,
      kind,
      owners: [{ name: id, pid: 95 }],
    });
    const listeners = [
      demoListener("127.0.0.1", "resolver", "system"),
      demoListener("127.0.0.1", "first", "ours"),
      demoListener("127.0.0.2", "second", "ours"),
    ];
    await page.route("**/api/v1/snapshot", async (route) => {
      const response = await route.fetch(),
        json = await response.json();
      json.ports.unregistered = listeners;
      await route.fulfill({ response, json });
    });
    for (const port of [53, 31055]) {
      await page.route("**/api/v1/ports/" + port + "?proto=tcp", (route) =>
        route.fulfill({
          json: {
            schema: 1,
            port,
            verdict: "in use",
            permanent: [],
            lease: [],
            listeners: listeners.filter((l) => l.port === port),
          },
        }),
      );
    }
    await page.goto(url);
    await atlas.waitFor();
    assert.equal(await atlas.locator(".chip").count(), 4);
    await click("List");
    await atlas.getByRole("button", { name: "Collapse atlas" }).click();
    assert.equal(await atlas.locator(".web-row:visible").count(), 0);
    await atlas.getByRole("button", { name: "Expand atlas" }).click();
    await page.getByRole("button", { name: /Needs attention/ }).click();
    await page.locator("#sheet h2").getByText("Needs attention").waitFor();
    await click("Close");
    await atlas.getByText("Park all").click();
    await page.locator("#sheet .primary").click();
    await atlas.locator(".parked").first().waitFor();
    assert.equal(await atlas.locator(".parked").count(), 4);
    await atlas.getByText("worker", { exact: true }).waitFor();
    await atlas.getByText("Reactivate").first().click();
    await page.locator("#sheet .primary").click();
    await atlas.locator(".parked").first().waitFor({ state: "detached" });
    await page.locator("#toolbar [data-policy]").first().click();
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
    await page.getByLabel("All roles", { exact: true }).selectOption("service");
    await atlas.locator(".claim-context").first().waitFor();
    assert.equal(await atlas.getByText("worker", { exact: true }).count(), 0);
    await page.getByLabel("All roles", { exact: true }).selectOption("");
    await click("Check port");
    await page.getByLabel("Port number", { exact: true }).fill("31234");
    await page.locator("#sheet").getByText("Check", { exact: true }).click();
    await page
      .locator("#sheet")
      .getByText(/31234 · Reserved/)
      .waitFor();
    await click("Close");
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
    await page.goto(url + "/#/web");
    await atlas.locator(".web-row").first().waitFor();
    await app("sample").getByText("Park app").click();
    await page.locator("#sheet .primary").click();
    await app("sample").getByRole("switch", { checked: false }).waitFor();
    await app("sample").getByText("Reactivate", { exact: true }).click();
    await page.locator("#sheet .primary").click();
    await page.locator("#sheet").waitFor({ state: "hidden" });
    assert.equal(await atlas.locator(".web-row").count(), 4);
    await atlas.locator('a[href="http://127.0.0.1:31234/admin"]').waitFor();
    await atlas.getByRole("button", { name: "Collapse atlas" }).click();
    assert.equal(await atlas.locator(".web-row:visible").count(), 0);
    await atlas.getByRole("button", { name: "Expand atlas" }).click();
    const firstSwitch = atlas.getByRole("switch").first();
    await page.route(
      "**/parking/preview",
      (route) => route.fulfill({ json: { entries: [{}, {}], complete: true } }),
      { times: 1 },
    );
    await firstSwitch.click();
    await page.locator("#sheet").getByText("Ambiguous port").waitFor();
    await click("Close");
    for (const component of ["admin", "worker"]) {
      const toggle = atlas.getByRole("switch", {
        name: new RegExp("Park " + component + " port"),
      });
      await page.route(
        "**/parking/preview",
        async (route) => {
          const response = await route.fetch();
          const plan = await response.json();
          // Another client replaced this reservation at the same port.
          plan.entries[0].id += "-replacement";
          await route.fulfill({ response, json: plan });
        },
        { times: 1 },
      );
      await toggle.click();
      await page.locator("#sheet").getByText("Reservation changed").waitFor();
      assert.equal(await page.locator("#sheet .primary").count(), 0);
      await click("Close");
      await toggle.click();
      await page.locator("#sheet .primary").waitFor();
      await click("Close");
    }
    await firstSwitch.click();
    await page.locator("#sheet .primary").waitFor();
    await click("Close");
    await atlas.getByText("Park app", { exact: true }).click();
    await page.locator("#sheet .primary").click();
    await atlas.getByRole("switch", { checked: false }).first().waitFor();
    assert.equal(
      await atlas.getByRole("switch", { checked: false }).count(),
      4,
    );
    await atlas.getByText("Reactivate", { exact: true }).click();
    await page.locator("#sheet .primary").click();
    await atlas.getByRole("switch", { checked: true }).first().waitFor();
    await atlas.getByRole("button", { name: "Manage atlas" }).click();
    await page.locator("#sheet").getByText("worker", { exact: true }).waitFor();
    await click("Close");
    await atlas.getByText("Release all").click();
    await page.locator("#sheet input").waitFor();
    assert.equal(await page.locator("#sheet button.danger").isDisabled(), true);
    await click("Close");
    assert.deepEqual(requests, [["HEAD", "/"]]);
    const appearance = page.getByRole("button", { name: /^Appearance/ });
    await appearance.click();
    await page.getByRole("button", { name: "Dark", exact: true }).click();
    await page.getByRole("button", { name: "Iris", exact: true }).click();
    await page.locator("#sheet").getByText("Close", { exact: true }).click();
    await page.reload();
    assert.match(await appearance.innerText(), /Dark · Iris/);
    await page.getByRole("button", { name: "Refresh settings" }).click();
    await page.getByLabel("Refresh interval").selectOption("15");
    await page.locator("#sheet").getByText("Close", { exact: true }).click();
    const about = workspace.locator("#page");
    const repo = "https://github.com/michelabboud/troll";
    const version = workspace.locator(".brand .version");
    await version.click();
    await about.getByRole("heading", { name: "About Troll" }).waitFor();
    await about.locator('img[src="/hero.webp"]').waitFor();
    for (const href of [
      repo,
      "https://crates.io/crates/troll",
      repo + "/releases",
      repo + "/issues",
      repo + "/issues/new",
      repo + "/security/policy",
      repo + "/blob/main/CONTRIBUTING.md",
      "/docs",
    ]) {
      await about
        .locator('a[href="' + href + '"]')
        .first()
        .waitFor();
    }
    const checkMethods = async (width) => {
      for (const [name, command] of [
        ["macOS / Linux", "install.sh"],
        ["Windows", "install.ps1"],
        ["Homebrew", "brew install michelabboud/troll/troll"],
        ["Cargo", "cargo install troll --locked"],
        ["Downloads", null],
      ]) {
        const button = about.getByRole("button", { name, exact: true });
        await button.click();
        assert.equal(await button.getAttribute("aria-pressed"), "true");
        if (command) {
          await about.locator("code").filter({ hasText: command }).waitFor();
        } else {
          await about
            .locator('a[href="' + repo + '/releases/latest"]')
            .first()
            .waitFor();
        }
        assert.equal(
          await page.evaluate(() => document.documentElement.scrollWidth),
          width,
          "About " + name,
        );
      }
    };
    await checkMethods(1440);
    await about.getByText("Verify your installation", { exact: true }).click();
    await about.getByText("Upgrade Troll", { exact: true }).click();
    for (const cmd of [
      "troll --version",
      "troll upgrade --check",
      "troll upgrade",
    ]) {
      await about.getByText(cmd, { exact: true }).waitFor();
    }
    await page
      .context()
      .grantPermissions(["clipboard-read", "clipboard-write"], {
        origin: url,
      });
    await about.getByRole("button", { name: "Copy version details" }).click();
    const copied = await page.evaluate(() => navigator.clipboard.readText());
    assert.equal(
      copied,
      "Troll " + (await version.textContent()) + " · Web UI",
    );
    await about.getByText("Version copied", { exact: true }).waitFor();
    await page.evaluate(() => {
      navigator.clipboard.writeText = async () => {
        throw new Error("Denied");
      };
    });
    await about.getByRole("button", { name: "Copy version details" }).click();
    await page.locator("#sheet").getByText(copied, { exact: true }).waitFor();
    await page.locator("#sheet").getByText("Close", { exact: true }).click();
    await page.evaluate(() => {
      delete navigator.clipboard.writeText;
    });
    const token = await page
      .locator('meta[name="troll-token"]')
      .getAttribute("content");
    assert.ok(
      token && !copied.includes(token),
      "Clipboard must exclude the token",
    );
    assert.ok(!/atlas|sample|troll-workspace-/i.test(copied));
    await about.getByText("Install as a service", { exact: true }).click();
    await page.waitForURL(url + "/#/service");
    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole("button", { name: "Navigation", exact: true }).click();
    await page.locator("#navigation-drawer a[href='#/apps']").click();
    await page.locator("#navigation-drawer").waitFor({ state: "hidden" });
    await page.locator("#toolbar .docs-link").click();
    await page.locator(".api-operations details").first().waitFor();
    assert.equal(await page.locator(".api-operations details").count(), 32);
    await page.locator(".api-operations summary").first().click();
    await page
      .locator('[data-path="/healthz"]')
      .filter({ hasText: /independently/ })
      .waitFor();
    assert.match(
      await page.locator('[data-path="/api/v1/ports"]').first().textContent(),
      /Blocked/,
    );
    await page.locator(".doc-policy").filter({ hasText: /Off/ }).waitFor();
    await page.locator("#page a[href='#/openapi.json']").click();
    await page.locator(".api-reference > pre").waitFor();
    assert.equal(
      await page.locator("#page a[download]").getAttribute("href"),
      "/openapi.json",
    );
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
        .waitFor({ state: "attached" });
      if (id === "unclaimed") {
        await page
          .locator(".listener-panel")
          .filter({ hasText: "second" })
          .getByText("Explain")
          .click();
        await page.locator("#sheet").getByText("Claim port").click();
        await page.locator("#field-bind").waitFor();
        assert.equal(
          await page.locator("#field-bind").inputValue(),
          "127.0.0.2",
        );
        await page.locator("#dialog-cancel").click();
      }
      if (id === "system") {
        await page.locator(".listener-panel").getByText("resolver").waitFor();
        await click("Explain");
        await page
          .locator("#sheet")
          .getByText(/System listener/)
          .waitFor();
        assert.equal(
          await page.locator("#sheet").getByText("Claim port").count(),
          0,
        );
        await click("Close");
        assert.equal(
          await page
            .locator("#page")
            .getByText("Claim", { exact: true })
            .count(),
          0,
        );
      }
      if (id === "leases") await page.locator(".lease-panel").first().waitFor();
      if (id === "about") await checkMethods(390);
      if (id === "tools") {
        assert.equal(await page.locator("#page .tool").count(), 12);
        await click("Doctor");
        await page
          .locator("#sheet")
          .getByText(/Registry checks/)
          .first()
          .waitFor();
        await click("Close");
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
          .getByPlaceholder("Search service logs")
          .fill("no_such_log_marker_901");
        assert.equal(
          await page.locator(".service-logs button").first().isDisabled(),
          true,
        );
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
