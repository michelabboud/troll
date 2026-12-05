"""The small and dense registries seed as expected and the console shows them."""

import json
import re
import unittest

from playwright.async_api import expect

from scale_fixture import (
    DENSE,
    DENSITY_VIEWPORT,
    DRIFT,
    LAYOUTS,
    PORTS,
    SECTIONS,
    SMALL,
    STATE_LABELS,
    ZONES,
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
    state: entry.querySelector(".entry-facts .state-line .state")?.textContent ?? null,
    text: entry.textContent,
    zoneLinks: [...entry.querySelectorAll("a.row-note")].map(link => link.textContent),
    conflictItems: entry.querySelectorAll(".zone-conflicts li").length,
  }))]))"""
# Bidirectional isolate characters are removed from both sides of a text comparison, so that
# the check does not depend on whether the renderer or the fixture carries them.
ISOLATES = dict.fromkeys(range(0x2066, 0x206A))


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
                self.assertIn(zone["reason"].translate(ISOLATES), row["text"].translate(ISOLATES))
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
                    self.assertIn(entry["text"].translate(ISOLATES), row["text"].translate(ISOLATES), key)
            self.assertEqual(await page.locator(
                "#registry-rows :is(img, script, style, b, iframe), #registry-rows a[href*='example.invalid']").count(), 0)
            self.assertEqual(dialogs, [])

    async def test_density_measurement_counts_whole_entries(self):
        expected = self.expected
        async with self.console_page() as page:
            await page.set_viewport_size(DENSITY_VIEWPORT)
            await open_scale_console(page, self.troll, expected)
            density = await measure_entry_density(page)
            for section, figures in density.items():
                self.assertEqual(figures["entries"], expected["sections"][section]["entries"], section)
                self.assertGreater(figures["row_height_median"], 0, section)
                self.assertGreaterEqual(figures["fit_at_median_height"], 1, section)
                self.assertLessEqual(figures["fit_from_section_top"], figures["fit_rows_only"], section)
                self.assertLessEqual(figures["fit_rows_only"], figures["entries"], section)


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
