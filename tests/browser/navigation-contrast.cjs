const assert = require("node:assert/strict");

// Chromium serializes color-mix() as color(srgb ... / alpha). Let the
// browser composite that tint over the rail before measuring WCAG contrast.
function selectedContrast(link) {
  const ctx = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  function luminance() {
    const [r, g, b] = ctx.getImageData(0, 0, 1, 1).data.slice(0, 3);
    function linear(channel) {
      const v = channel / 255;
      return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
    }
    return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
  }
  function paint(color) {
    ctx.fillStyle = color;
    ctx.fillRect(0, 0, 1, 1);
  }
  const workspace = document.querySelector("#workspace");
  const results = {};
  for (const mode of ["system", "daylight", "graphite"]) {
    if (mode === "system") document.documentElement.removeAttribute("data-theme");
    else document.documentElement.dataset.theme = mode;
    for (const palette of ["Mint", "Harbor", "Iris", "Amber", "Rose", "Graphite"]) {
      workspace.dataset.palette = palette;
      for (const node of [link.closest("aside"), link.closest("nav"), link]) {
        paint(getComputedStyle(node).backgroundColor);
      }
      const bg = luminance();
      paint(getComputedStyle(link).color);
      const fg = luminance();
      results[mode + "/" + palette] = (Math.max(bg, fg) + 0.05) / (Math.min(bg, fg) + 0.05);
    }
  }
  return results;
}

module.exports = async function navigationContrast(browser, url) {
  for (const width of [1440, 390]) {
    const page = await browser.newPage({ viewport: { width, height: 844 }, colorScheme: "light" });
    try {
      await page.goto(url + "/#/claims");
      if (width === 390) await page.getByRole("button", { name: "Navigation", exact: true }).click();
      const link = page.locator('#workspace nav a[aria-current="page"][href="#/claims"]');
      await link.waitFor();
      await page.mouse.move(width - 1, 1);
      for (const state of ["selected", "hover", "focus"]) {
        if (state === "hover") await link.hover();
        if (state === "focus") {
          await page.mouse.move(width - 1, 1);
          await link.focus();
        }
        const ratios = await link.evaluate(selectedContrast);
        for (const [theme, ratio] of Object.entries(ratios)) {
          assert.ok(ratio >= 4.5, `${width}px ${state} ${theme} navigation contrast ${ratio.toFixed(2)}:1`);
        }
      }
    } finally {
      await page.close();
    }
  }
};
