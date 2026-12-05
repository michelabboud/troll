"""The small and dense registries seed as expected and the console shows them."""

import json
import re
import unittest
from collections import Counter

from playwright.async_api import async_playwright, expect

from scale_fixture import (
    DENSE,
    DENSITY_AREA_PX,
    DENSITY_VIEWPORT,
    DRIFT,
    LAYOUTS,
    PORTS,
    SECTIONS,
    SMALL,
    STATE_LABELS,
    ZONES,
    measure_density,
    measure_entry_density,
    open_scale_console,
    running_scale_troll,
    seed_scale_case,
)
from test_console import ConsoleTestCase


# Where each section's entries are rendered: `article.entry` nodes inside these containers.
ROW_CONTAINERS = {
    "apps": "#app-groups",
    "services_and_singles": "#single-claim-rows",
    "leases": "#lease-rows",
    "unclaimed": "#unregistered-rows",
    "zones": "#zone-rows",
}
READ_ROWS = """containers => Object.fromEntries(Object.entries(containers).map(([name, selector]) => [
  name, [...document.querySelectorAll(`${selector} .entry`)].map(entry => ({
    id: entry.id,
    focusKey: entry.dataset.focusKey,
    port: entry.querySelector(".entry-port .port")?.textContent ?? null,
    bind: entry.querySelector(".entry-port .bind")?.textContent ?? null,
    state: entry.querySelector(".entry-facts > .state-line .state")?.textContent ?? null,
    text: entry.textContent,
    zoneLinks: [...entry.querySelectorAll("a.row-note")].map(link => link.textContent),
    conflictItems: entry.querySelectorAll(".zone-conflicts li").length,
  }))]))"""
ENTRY_NAMES = "() => [...document.querySelectorAll('#registry-rows .entry')].map(node => node.getAttribute('aria-label'))"


def registered(expected):
    return [entry for entry in expected["entries"].values() if entry["tier"] != "unregistered"]


class ScaleChecks:
    """Every check runs for each case; subclasses name the case."""

    case: str

    def setUp(self):
        super().setUp()
        self.expected = seed_scale_case(self.troll, self.case)

    def api(self, path):
        status, body = self.http(path)
        self.assertEqual(status, 200)
        return body

    def test_seeded_registry_matches_expectations(self):
        expected = self.expected
        ports = self.api(PORTS)
        rows = {(row["port"], row["bind"]) for tier in ("apps", "services", "leases") for row in ports[tier]}
        self.assertEqual(rows, {(e["port"], e["bind"]) for e in registered(expected)})
        self.assertEqual(len(ports["leases"]), expected["sections"]["leases"]["entries"])
        for entry in expected["entries"].values():
            if entry["used_by"]:
                row, = (r for r in ports["services"] if r["port"] == entry["port"])
                self.assertEqual(row["used_by"], entry["used_by"])
        zones = self.api(ZONES)
        self.assertEqual({zone["label"]: zone["enabled"] for zone in zones["zones"]},
                         {label: zone["enabled"] for label, zone in expected["zones"].items()})
        self.assertEqual(zones["conflict_count"], expected["drift"]["zone_conflicts"])
        self.assertEqual(len(zones["conflicts"]), sum(len(z["conflicts"]) for z in expected["zones"].values()))
        drift = self.api(DRIFT)["counts"]
        for name in ("leases_expiring", "zone_conflicts"):
            self.assertEqual(drift[name], expected["drift"][name], name)
        layout = LAYOUTS[self.case]
        self.assertEqual(expected["port_entries"], len(expected["entries"]))
        self.assertEqual(expected["sections"]["apps"]["groups"], len(layout.app_components))
        self.assertGreater(len(expected["named"]["overlapping_zone_ports"]), 0)
        for name in ("hostile", "bidirectional", "long", "unknown_status", "listening",
                     "shared_services", "one_member_stacks", "multi_member_stacks", "expiring_leases"):
            self.assertTrue(expected["named"][name], name)

    async def test_console_renders_expected_sections_states_and_drift(self):
        expected = self.expected
        async with self.console_page() as page:
            await open_scale_console(page, self.troll, expected)
            shown = await page.evaluate(READ_ROWS, ROW_CONTAINERS)
            for section in SECTIONS:
                self.assertEqual(len(shown[section]), expected["sections"][section]["entries"], section)
                for row in shown[section]:
                    self.assertEqual(row["focusKey"], row["id"])
            names = Counter(await page.evaluate(ENTRY_NAMES))
            self.assertEqual([name for name, count in names.items() if count > 1], [])
            for section in ("apps", "services_and_singles", "leases", "unclaimed"):
                want = {(str(e["port"]), e["bind"], STATE_LABELS[e["state"]])
                        for e in expected["entries"].values() if e["section"] == section}
                got = {(row["port"], row["bind"], row["state"]) for row in shown[section]}
                self.assertEqual(got, want, section)
            unknown = [row for section in ("apps", "services_and_singles", "leases") for row in shown[section]
                       if row["state"] == STATE_LABELS["unknown"]]
            self.assertEqual(len(unknown), len(expected["named"]["unknown_status"]))
            self.assertEqual(await page.locator("#app-groups article.group").count(),
                             expected["sections"]["apps"]["groups"])
            self.assertEqual(await page.locator("#lease-rows article.group").count(),
                             expected["sections"]["leases"]["stacks"])
            for name, count in expected["drift"].items():
                await expect(page.locator(f'[data-drift="{name}"] [data-count]')).to_have_text(str(count))

    async def test_zones_overlap_and_text_renders_as_text(self):
        expected = self.expected
        dialogs = []
        async with self.console_page() as page:
            page.on("dialog", lambda dialog: dialogs.append(dialog.message))
            await open_scale_console(page, self.troll, expected)
            shown = await page.evaluate(READ_ROWS, ROW_CONTAINERS)
            by_id = {row["id"]: row for row in shown["zones"]}
            for label, zone in expected["zones"].items():
                row = by_id[f"zone-row-{label}"]
                self.assertIn("Enabled" if zone["enabled"] else "Disabled", row["text"])
                self.assertIn(zone["reason"], row["text"])
                self.assertEqual(row["conflictItems"], len(zone["conflicts"]), label)
            overlap = set(expected["named"]["overlapping_zone_ports"])
            overlapped = [row for section in ("apps", "services_and_singles") for row in shown[section]
                          if int(row["port"]) in overlap]
            self.assertEqual(len(overlapped), len(overlap))
            for row in overlapped:
                self.assertGreaterEqual(len(row["zoneLinks"]), 2, row["port"])

            literal = {"hostile": "hostile", "bidirectional": "bidirectional", "long": "long"}
            for group in literal:
                for key in expected["named"][group]:
                    entry = expected["entries"][key]
                    if entry["section"] == "apps":
                        continue
                    row, = (r for r in shown[entry["section"]]
                            if r["port"] == str(entry["port"]) and r["bind"] == entry["bind"])
                    self.assertIn(entry["text"], row["text"], key)
            self.assertEqual(await page.locator(
                "#registry-rows :is(img, script, style, b, iframe), #registry-rows a[href*='example.invalid']").count(), 0)
            self.assertEqual(dialogs, [])

    async def test_density_measurement_counts_whole_entries(self):
        expected = self.expected
        async with self.console_page() as page:
            await page.set_viewport_size(DENSITY_VIEWPORT)
            await open_scale_console(page, self.troll, expected)
            for layout in ("Cards", "List"):
                await page.get_by_role("button", name=layout, exact=True).click()
                density = await measure_entry_density(page)
                for section, figures in density.items():
                    with self.subTest(layout=layout, section=section):
                        self.assertEqual(figures["entries"], expected["sections"][section]["entries"])
                        self.assertGreater(figures["row_height_median"], 0)
                        self.assertLessEqual(figures["fit_from_section_top"], figures["fit_rows_only"])
                        self.assertLessEqual(figures["fit_rows_only"], figures["entries"])
                        if layout == "List":
                            self.assertEqual(figures["max_entries_per_row"], 1)
                        if figures["max_entries_per_row"] == 1:
                            self.assertEqual(figures["fit_at_median_height"],
                                             int(DENSITY_AREA_PX // figures["row_height_median"]))
                        else:
                            self.assertIsNone(figures["fit_at_median_height"])


class SmallCaseTests(ScaleChecks, ConsoleTestCase):
    case = SMALL


class DenseCaseTests(ScaleChecks, ConsoleTestCase):
    case = DENSE

    def test_dense_case_has_about_120_entries_of_every_kind(self):
        sections = self.expected["sections"]
        self.assertTrue(115 <= self.expected["port_entries"] <= 125, self.expected["port_entries"])
        self.assertGreaterEqual(sections["apps"]["groups"], 8)
        self.assertGreaterEqual(sections["services_and_singles"]["legacy"], 20)
        self.assertGreaterEqual(sections["services_and_singles"]["services"], 12)
        self.assertGreaterEqual(sections["leases"]["standalone"], 14)
        self.assertGreaterEqual(sections["leases"]["stacks"], 7)
        self.assertGreaterEqual(sections["unclaimed"]["entries"], 24)
        self.assertGreaterEqual(sections["zones"]["entries"], 4)
        self.assertGreaterEqual(len(self.expected["named"]["one_member_stacks"]), 2)
        self.assertGreaterEqual(sum(1 for z in self.expected["zones"].values() if not z["enabled"]), 1)


# Fixed geometry for `measure_density`: a 60 px heading over the entries, a
# 16 px / 20 px lead line, and no transforms. Every figure below follows from it.
GEOMETRY_PAGE = """<!doctype html><style>
  body, p { margin: 0; }
  body { font: 16px/20px sans-serif; }
  h2 { margin: 0; height: 60px; }
  .grid { display: grid; grid-template-columns: repeat(3, 200px); row-gap: 40px; align-items: start; }
  .entry { margin: 0; }
  .grid .entry { height: 160px; }
  .grid .entry.tall { height: 200px; }
  .column .entry { height: 130px; }
  .column .entry + .entry { margin-top: 20px; }
</style>
<section id="grid"><h2>Grid</h2><div class="grid">
  <article class="entry"><p class="entry-name">a</p></article><article class="entry"></article><article class="entry"></article>
  <article class="entry"></article><article class="entry tall"></article><article class="entry"></article>
  <article class="entry"></article><article class="entry"></article><article class="entry"></article>
  <article class="entry"></article>
</div></section>
<section id="column"><h2>Column</h2><div class="column">
  <article class="entry"><p class="entry-name">a</p></article><article class="entry"></article>
  <article class="entry"></article><article class="entry"></article><article class="entry"></article>
</div></section>"""


class DensityMeasurementGeometryTests(unittest.IsolatedAsyncioTestCase):
    """`measure_density` returns exact figures for a known grid and a known single column."""

    async def test_exact_figures_for_a_grid_and_a_single_column(self):
        async with async_playwright() as playwright:
            browser = await playwright.chromium.launch()
            try:
                page = await browser.new_page(viewport=DENSITY_VIEWPORT)
                await page.set_content(GEOMETRY_PAGE)
                # Rows of 3, 3, 3 and 1 entries, 160 px high except the second
                # (200 px, its tall entry), 40 px apart, below the 60 px heading.
                self.assertEqual(await measure_density(page, "#grid", ".entry"), {
                    "entries": 10,
                    "fit_from_section_top": 6,   # row bottoms at 220, 460, 660 and 860
                    "fit_rows_only": 9,          # 160 + 200 + 160 = 520; + 160 > 600
                    "max_entries_per_row": 3,
                    "fit_at_median_height": None,
                    "row_height_min": 160, "row_height_median": 160, "row_height_max": 200,
                    "line_height": 20, "median_row_lines": 8,
                    "section_height": 60 + 160 + 40 + 200 + 40 + 160 + 40 + 160,
                })
                # Five 130 px entries, 20 px apart, below the 60 px heading.
                self.assertEqual(await measure_density(page, "#column", ".entry"), {
                    "entries": 5,
                    "fit_from_section_top": 3,   # bottoms at 190, 340, 490, 640 and 790
                    "fit_rows_only": 4,          # 4 x 130 = 520; 5 x 130 > 600
                    "max_entries_per_row": 1,
                    "fit_at_median_height": 4,   # 600 // 130
                    "row_height_min": 130, "row_height_median": 130, "row_height_max": 130,
                    "line_height": 20, "median_row_lines": 6.5,
                    "section_height": 60 + 5 * 130 + 4 * 20,
                })
            finally:
                await browser.close()


class SeedingIsDeterministicTests(unittest.TestCase):
    """Two seedings of the same case differ only in the ports troll's allocator chooses for leases."""

    @staticmethod
    def stable(case):
        with running_scale_troll(case) as (_troll, expected):
            return json.dumps({
                "expected": {k: v for k, v in expected.items() if k not in ("entries", "listener_view")},
                "entries": {k: v for k, v in expected["entries"].items() if v["tier"] != "lease"},
                "lease_states": [(k, v["status"]) for k, v in expected["entries"].items() if v["tier"] == "lease"],
                "unclaimed": expected["listener_view"]["unclaimed"],
            }, sort_keys=True)

    def test_same_case_seeds_the_same_expectations(self):
        first = self.stable(SMALL)
        self.assertEqual(first, self.stable(SMALL))
        self.assertTrue(re.search(r"scale-stack-02", first))


if __name__ == "__main__":
    unittest.main()
