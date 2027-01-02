"""The shared Cards / List renderer, search, summaries and styling, in Chromium."""

import asyncio
import json
import re
import socket as net
import subprocess
import unicodedata
from datetime import datetime, timedelta, timezone
from urllib.parse import parse_qs, urlsplit

from playwright.async_api import expect

from fixture import CLAIM_PORT, CLAIM_PROJECT, LOOPBACK, RELEASE_APP, WAIT_SECONDS
from scale_fixture import (
    DENSE,
    DENSITY_AREA_PX,
    DENSITY_VIEWPORT,
    measure_entry_density,
    open_scale_console,
    running_scale_troll,
    seed_scale_case,
)
from test_console import (
    CLAIM_PATH,
    LISTED_PORTS_EFFECT,
    PORTS,
    SNAPSHOT,
    fulfill_snapshot,
    RECORD_LISTENERS,
    UNNAMED_STATIC_CONTROLS,
    ConsoleTestCase,
    expect_release_description,
    mutations_from,
)


DRIFT = "/dashboard/api/v1/drift"
APPS = "/dashboard/api/v1/apps"
ZONES = "/dashboard/api/v1/zones"
DENSITY_KEY = "troll.console.density"
POLL_INTERVAL_MS = 5_000
START = datetime(2026, 1, 1, 11, 59, tzinfo=timezone.utc)
NOW = datetime(2026, 1, 1, 12, 0, tzinfo=timezone.utc)
LONG_SERVICE = "Archive " + "replication " * 9 + "שלום"
LONG_DEPENDENTS = [f"dependent-project-{index}" for index in range(8)]
LONG_CONTAINER = "long-values-container-" + "x" * 60
LONG_RANGES = [f"{start}-{start + 9}" for start in range(45000, 45120, 10)]
LONG_BIND = "fd12:3456:789a:bcde:f012:3456:789a:bcde"
# Just above the 47rem breakpoint: the narrowest width with one-line List rows.
NARROWEST_LIST_WIDTH = 760


def instant(offset):
    return (NOW + timedelta(seconds=offset)).isoformat().replace("+00:00", "Z")


def socket(port, identity, *, bind=LOOPBACK, kind="ours", owners=()):
    return {"id": identity, "port": port, "bind": bind, "kind": kind,
            "owners": [{"pid": pid, "name": name} for pid, name in owners]}


def claim(port, project, service, *, status: str | None = "listening", **fields):
    row = {
        "port": port, "bind": LOOPBACK, "project": project, "service": service, "role": "app",
        "claimed_by": "fixture-user", "claimed": "2026-01-01", "tag": f"claim-{port}",
        "status": status, "listeners": [socket(port, f"s{port}")] if status == "listening" else [],
    }
    row.update(fields)
    return row


def lease(port, project, purpose, *, leased, expires, state="active", **fields):
    row = {
        "port": port, "bind": LOOPBACK, "project": project, "purpose": purpose,
        "holder": "fixture-lane", "tag": f"lease-{port}", "leased_at": instant(leased),
        "expires_at": instant(expires), "state": state, "status": "silent", "listeners": [],
    }
    row.update(fields)
    return row


def synthetic_registry():
    """Reads for every tier, detail and expiry case the Console renders."""
    orchard = [
        claim(41010, "orchard", "Orchard web", component="web", web={"scheme": "http", "path": "/"},
              listeners=[socket(41010, "s41010", owners=[(4100, "orchard-web")])]),
        claim(41011, "orchard", "Orchard worker", component="worker", status="silent"),
        claim(41012, "orchard", "Orchard API", component="api", bind="::1", status=None,
              web={"scheme": "https", "path": "/v1"}),
    ]
    for row in orchard[2:]:
        del row["status"]
    singles = [
        claim(41020, "beacon", "Beacon dashboard", web={"scheme": "http", "path": "/"}),
        claim(41021, "long-values", LONG_SERVICE, bind="0.0.0.0", status="silent",
              web={"scheme": "http", "path": "/status//detail"}),
        claim(41022, "lan-only", "Bound to one interface", bind="192.0.2.10",
              web={"scheme": "http", "path": "/"}),
        claim(41023, "malformed-web", "Unsupported web scheme", web={"scheme": "ftp", "path": "/"}),
        claim(41024, "wildcard", "Bound to every IPv6 address", bind="::", status="silent",
              web={"scheme": "http", "path": "/"}),
        claim(41025, "double-slash", "Path with a leading double slash", status="silent",
              web={"scheme": "http", "path": "//attacker.example/x"}),
    ]
    services = [
        claim(41030, "harbor-db", "Harbor database", role="service", used_by=["orchard", "beacon"],
              container="harbor-db-1"),
        claim(41031, "long-dependents", "Shared cache", role="service", status="silent",
              used_by=LONG_DEPENDENTS, container=LONG_CONTAINER),
    ]
    stack = [
        lease(42020, "beacon", "Beacon preview", leased=-1800, expires=1800, component="frontend",
              group="beacon-preview", group_tag="stack-tag-1"),
        lease(42021, "beacon", "Beacon preview", leased=-1800, expires=1800, component="backend",
              group="beacon-preview", group_tag="stack-tag-1"),
    ]
    solo_stack = [
        lease(42030, "atlas", "Atlas soak", leased=-600, expires=3000, component="api",
              group="atlas-soak", group_tag="stack-tag-2"),
    ]
    leases = [
        lease(42010, "atlas", "Under five minutes", leased=-3300, expires=240, holder_pid=777),
        lease(42011, "atlas", "Exactly five minutes", leased=-3300, expires=300),
        lease(42012, "atlas", "One hour", leased=-3600, expires=3600),
        lease(42013, "atlas", "Overdue", leased=-3600, expires=-60, state="overdue"),
        lease(42014, "atlas", "Reclaimable", leased=-7200, expires=-600, state="reclaimable"),
        lease(42015, "atlas", "State unknown", leased=-600, expires=600, state="unknown"),
        lease(42016, "atlas", "Invalid interval", leased=1200, expires=600),
        lease(42017, "atlas", "State unknown, under five minutes", leased=-600, expires=240, state="unknown"),
        *stack, *solo_stack,
    ]
    unregistered = [
        socket(43010, "501", kind="third-party", owners=[(48213, "node")]),
        socket(43011, "502", kind="unknown"),
    ]
    lists = {"schema": 1, "complete": True, "skipped_rows": 0}
    conflict = {"label": "legacy-range", "tier": "permanent", "port": 41020, "project": "beacon"}
    permanent = orchard + singles
    return {
        PORTS: {**lists, "apps": permanent, "services": services, "leases": leases,
                "unregistered": unregistered},
        DRIFT: {
            **lists, "listening_unclaimed": unregistered, "claimed_silent": [],
            "leases_expiring": [], "zone_conflicts": [conflict],
            "counts": {"listening_unclaimed": 2, "claimed_silent": 0, "leases_expiring": 0,
                       "zone_conflicts": 1},
        },
        APPS: {"schema": 1, "apps": [{"app": "orchard", "tag": "app-orchard", "entries": orchard}]},
        ZONES: {"schema": 1, "zones": [{
            "label": "legacy-range", "enabled": True, "ports": ["41020", "42000-42009"],
            "reason": "Old CI runners", "tag": "zone-tag",
        }], "conflicts": [conflict]},
    }


# Hand references to the page so a later check can compare node identity.
MARK_NODES = """() => {
    const rows = document.getElementById('registry-rows');
    window.viewNodes = {
        entries: [...rows.querySelectorAll('.entry')],
        controls: [...rows.querySelectorAll('[data-focus-key]')],
        listeners: [...document.querySelectorAll(':is(#unregistered-rows, #no-claim-rows) .entry')],
    };
    return window.viewNodes.entries.length;
}"""

SAME_NODES = """() => {
    const rows = document.getElementById('registry-rows');
    const now = {
        entries: [...rows.querySelectorAll('.entry')],
        controls: [...rows.querySelectorAll('[data-focus-key]')],
        listeners: [...document.querySelectorAll(':is(#unregistered-rows, #no-claim-rows) .entry')],
    };
    // An empty list of listeners would compare equal to anything: it must hold entries.
    return Object.fromEntries(Object.entries(now).map(([name, nodes]) => [name,
        nodes.length > 0 && nodes.length === window.viewNodes[name].length &&
        nodes.every((node, index) => node === window.viewNodes[name][index])]));
}"""

UNIQUE_IDENTIFIERS = """() => {
    const ids = [...document.querySelectorAll('[id]')].map(node => node.id);
    const keys = [...document.querySelectorAll('[data-focus-key]')].map(node => node.dataset.focusKey);
    return {ids: ids.length - new Set(ids).size, keys: keys.length - new Set(keys).size, controls: keys.length};
}"""

COUNT_LISTENERS = """() => {
    window.listenersAdded = 0;
    const add = EventTarget.prototype.addEventListener;
    EventTarget.prototype.addEventListener = function(...args) {
        window.listenersAdded += 1;
        return add.apply(this, args);
    };
}"""

# The CSP forbids inline styles and handlers; the renderer must not set them at runtime.
INLINE_ATTRIBUTES = """() => {
    const rows = document.getElementById('registry-rows');
    return [rows, ...rows.querySelectorAll('*')].flatMap(node => [...node.attributes]
        .filter(attribute => attribute.name === 'style' || attribute.name.startsWith('on'))
        .map(attribute => `${node.id || node.localName} ${attribute.name}`));
}"""

COUNT_MODALS = """() => {
    window.modalOpens = 0;
    const showModal = HTMLDialogElement.prototype.showModal;
    HTMLDialogElement.prototype.showModal = function() {
        window.modalOpens += 1;
        return showModal.call(this);
    };
}"""


def entry(page, entry_id):
    return page.locator(f'[id="{entry_id}"]')


APPS_SCREEN = "/?screen=apps"


def server_members(responses):
    """Answer /apps as the service does: every project's permanent entries."""
    ports = responses[PORTS]
    projects = {}
    for row in ports["apps"] + ports["services"]:
        projects.setdefault(row["project"], []).append(row)
    responses[APPS] = {"schema": 1, "apps": [
        {"app": name, "tag": f"app-{name}", "entries": rows} for name, rows in sorted(projects.items())]}
    return responses


def project(page, name):
    return page.locator("#project-rows").get_by_role("region", name=name, exact=True)


# Count calls to the screen router so a doubled listener would show.
COUNT_ROUTING = """() => {
    window.routed = 0;
    const apply = window.applyLocation;
    window.applyLocation = function() {
        window.routed += 1;
        return apply();
    };
}"""


class SyntheticPage(ConsoleTestCase):
    """The console served a synthetic registry, with a paused page clock."""

    async def asyncSetUp(self):
        await super().asyncSetUp()
        self.responses = synthetic_registry()

    async def load(self, page, *, density=None, paused_clock=True, path=""):
        async def respond(route):
            if route.request.method != "GET":
                await route.abort()
                return
            path = route.request.url.removeprefix(self.troll.origin)
            if path == SNAPSHOT:
                await fulfill_snapshot(route, self.responses)
            elif path in self.responses:
                await route.fulfill(json=self.responses[path])
            else:
                await route.continue_()

        await page.route(f"{self.troll.origin}/dashboard/api/v1/**", respond)
        if density:
            await page.add_init_script(f'localStorage.setItem("{DENSITY_KEY}", "{density}")')
        if paused_clock:
            await page.clock.install(time=START)
            await page.clock.pause_at(NOW)
        else:
            await page.clock.set_fixed_time(NOW)
        if path:
            reply = await page.goto(self.troll.origin + path)
            self.assertEqual(reply.status, 200)
            await expect(page.locator("#claim-port")).to_be_enabled()
        else:
            await self.load_console(page)
        await expect(page.locator(".entry").first).to_be_visible()

    async def poll(self, page):
        last_refresh = page.locator("#last-refresh")
        previous = await last_refresh.get_attribute("datetime")
        self.assertIsNotNone(previous)
        await page.clock.run_for(POLL_INTERVAL_MS)
        await expect(last_refresh).not_to_have_attribute("datetime", previous)


    async def advance(self, page, seconds):
        """Move the page clock on and read again, so the render happens at the new time."""
        last_refresh = page.locator("#last-refresh")
        await page.clock.fast_forward(seconds * 1_000)
        await page.get_by_role("button", name="Refresh now").click()
        stamp = (NOW + timedelta(seconds=seconds)).isoformat(timespec="milliseconds").replace("+00:00", "Z")
        await expect(last_refresh).to_have_attribute("datetime", stamp)


def calm(responses):
    """Push every lease out of the five-minute window."""
    for row in responses[PORTS]["leases"]:
        if row["state"] != "overdue" and row["state"] != "reclaimable":
            row["expires_at"] = max(row["expires_at"], instant(3600))
    return responses


class SyntheticViewTests(SyntheticPage):
    async def test_identical_listener_endpoints_have_distinct_actions(self):
        self.responses[PORTS]["unregistered"].append(socket(43010, "503", owners=[(48214, "node")]))
        async with self.console_page() as page:
            await self.load(page)
            for identity in ("501", "503"):
                target = f"43010 on {LOOPBACK} · socket {identity}"
                listener = entry(page, f"unregistered-socket-{identity}")
                await expect(listener).to_have_accessible_name(f"Unregistered listener on port {target}")
                await expect(listener.get_by_role(
                    "button", name=f"Inspect details for unregistered listener on port {target}", exact=True,
                )).to_be_visible()
                await listener.get_by_role("button", name=f"Claim unregistered port {target}", exact=True).click()
                description = page.locator("#dialog-description")
                await expect(description).to_contain_text(f"socket {identity}")
                await expect(description).to_contain_text("all sockets")
                await page.get_by_role("dialog").get_by_role("button", name="Cancel", exact=True).click()

    async def test_display_marks_invisible_text_but_preserves_the_edit_value(self):
        row = next(row for row in self.responses[PORTS]["apps"] if row["port"] == 41020)
        row.update(service="before\u2028after\u2029", claimed_by=" \u00a0")
        async with self.console_page() as page:
            await self.load(page)
            single = entry(page, "permanent-port-41020-127-0-0-1")
            await expect(single).to_contain_text("beforeU+2028afterU+2029")
            await expect(single).to_contain_text("U+0020U+00A0")
            await single.get_by_role("button", name="Edit beacon on port 41020", exact=True).click()
            await expect(page.get_by_role("dialog").locator('[name="service"]')).to_have_value(row["service"])

    async def test_density_toggle_keeps_nodes_and_makes_no_requests(self):
        async with self.console_page() as page:
            await self.load(page)
            rows = page.locator("#registry-rows")
            cards = page.get_by_role("button", name="Cards", exact=True)
            list_button = page.get_by_role("button", name="List", exact=True)
            await expect(rows).not_to_have_class("list-view")
            await expect(cards).to_have_attribute("aria-pressed", "true")
            await expect(list_button).to_have_attribute("aria-pressed", "false")
            self.assertIsNone(await page.evaluate("key => localStorage.getItem(key)", DENSITY_KEY))
            self.assertEqual(await page.evaluate(INLINE_ATTRIBUTES), [])
            await page.evaluate(COUNT_MODALS)
            await page.evaluate(COUNT_LISTENERS)
            entries = await page.evaluate(MARK_NODES)
            self.assertGreaterEqual(entries, 20)
            before = await page.evaluate(UNIQUE_IDENTIFIERS)
            self.assertEqual((before["ids"], before["keys"]), (0, 0))

            requests = []
            page.on("request", lambda request: requests.append(request.url))
            edit = page.get_by_role("button", name="Edit beacon on port 41020", exact=True)
            for choice, toggle, other in (("list", list_button, cards), ("cards", cards, list_button)):
                listeners = await page.evaluate("() => window.listenersAdded")
                with self.subTest(density=choice, control="keyboard"):
                    await toggle.focus()
                    await page.keyboard.press("Enter")
                    await expect(toggle).to_be_focused()
                    await expect(toggle).to_have_attribute("aria-pressed", "true")
                    await expect(other).to_have_attribute("aria-pressed", "false")
                    if choice == "list":
                        await expect(rows).to_have_class("list-view")
                    else:
                        await expect(rows).not_to_have_class("list-view")
                    self.assertEqual(await page.evaluate("key => localStorage.getItem(key)", DENSITY_KEY), choice)
                    self.assertEqual(await page.evaluate(SAME_NODES),
                                     {"entries": True, "controls": True, "listeners": True})
                    self.assertEqual(await page.evaluate(UNIQUE_IDENTIFIERS), before)

                with self.subTest(density=choice, control="entry focus"):
                    # A density change while an entry control holds focus leaves it there.
                    await edit.focus()
                    await page.evaluate("value => saveDensity(value)", "cards" if choice == "list" else "list")
                    await page.evaluate("value => saveDensity(value)", choice)
                    await expect(edit).to_be_focused()
                    self.assertEqual(await page.evaluate(SAME_NODES),
                                     {"entries": True, "controls": True, "listeners": True})
                    self.assertEqual(await page.evaluate("() => window.listenersAdded"), listeners)
                    self.assertEqual(await page.evaluate(INLINE_ATTRIBUTES), [])

                with self.subTest(density=choice, control="action wiring"):
                    await edit.click()
                    dialog = page.get_by_role("dialog")
                    await expect(dialog).to_have_accessible_name("Edit claim on port 41020 · Beacon dashboard")
                    await dialog.get_by_role("button", name="Cancel").click()
                    await expect(dialog).to_be_hidden()
                    await expect(edit).to_be_focused()
                    self.assertEqual(await page.evaluate("() => window.modalOpens"),
                                     1 if choice == "list" else 2)
            self.assertEqual(requests, [])

    async def test_density_persists_and_survives_denied_storage(self):
        async with self.console_page() as page:
            await self.load(page, density="list")
            await expect(page.locator("#registry-rows")).to_have_class("list-view")
            await expect(page.get_by_role("button", name="List", exact=True)).to_have_attribute("aria-pressed", "true")

        async with self.console_page() as page:
            await self.load(page)
            await page.get_by_role("button", name="List", exact=True).click()
            await page.reload()
            await expect(page.locator(".entry").first).to_be_visible()
            await expect(page.locator("#registry-rows")).to_have_class("list-view")
            await expect(page.get_by_role("button", name="List", exact=True)).to_have_attribute("aria-pressed", "true")
            await page.get_by_role("button", name="Cards", exact=True).click()
            self.assertEqual(await page.evaluate("key => localStorage.getItem(key)", DENSITY_KEY), "cards")

        for label, script in (
            ("unknown value", f'localStorage.setItem("{DENSITY_KEY}", "dense")'),
            ("denied read and write", """(() => {
                Storage.prototype.getItem = function() { throw new DOMException('denied', 'SecurityError'); };
                Storage.prototype.setItem = function() { throw new DOMException('denied', 'SecurityError'); };
            })();"""),
        ):
            with self.subTest(storage=label):
                async with self.console_page() as page:
                    await page.add_init_script(script)
                    await self.load(page)
                    rows = page.locator("#registry-rows")
                    await expect(rows).not_to_have_class("list-view")
                    await page.get_by_role("button", name="List", exact=True).click()
                    await expect(rows).to_have_class("list-view")
                    await expect(page.locator("#last-refresh")).to_have_attribute("datetime", NOW.strftime("%Y-%m-%dT%H:%M:%S.000Z"))

    async def test_entries_cover_tiers_details_and_links(self):
        async with self.console_page() as page:
            writes = mutations_from(page)
            await self.load(page)
            apps = page.locator("#app-groups")
            group = apps.get_by_role("article", name="orchard", exact=True)
            await expect(group.get_by_role("heading", level=4)).to_have_text("orchard")
            await expect(group.locator(".group-title .small")).to_have_text("3 ports · 1 listening")
            for name in ("Add components to orchard", "Release app orchard"):
                await expect(group.get_by_role("button", name=name, exact=True)).to_be_visible()

            # Open appears only on a permanent claim with valid web fields and an eligible bind.
            links = {
                "permanent-port-41010-127-0-0-1": ("Open web on port 41010 (opens in a new tab)", "http://127.0.0.1:41010/"),
                "permanent-port-41012-__1": ("Open api on port 41012 (opens in a new tab)", "https://[::1]:41012/v1"),
                "permanent-port-41020-127-0-0-1": ("Open beacon on port 41020 (opens in a new tab)", "http://127.0.0.1:41020/"),
                "permanent-port-41021-0-0-0-0": ("Open long-values on port 41021 (opens in a new tab)",
                                                 "http://127.0.0.1:41021/status//detail"),
                "permanent-port-41024-__": ("Open wildcard on port 41024 (opens in a new tab)", "http://[::1]:41024/"),
                "permanent-port-41025-127-0-0-1": ("Open double-slash on port 41025 (opens in a new tab)",
                                                   "http://127.0.0.1:41025//attacker.example/x"),
            }
            for entry_id, (name, href) in links.items():
                with self.subTest(open_link=entry_id):
                    link = entry(page, entry_id).get_by_role("link", name=re.compile(r"^Open "))
                    await expect(link).to_have_count(1)
                    await expect(link).to_have_accessible_name(name)
                    await expect(link).to_have_attribute("href", href)
                    await expect(link).to_have_attribute("target", "_blank")
                    await expect(link).to_have_attribute("rel", "noopener noreferrer")
                    await expect(entry(page, entry_id).locator(".link-target")).to_have_text(href)
                    self.assertEqual(await link.evaluate("node => new URL(node.href).host"), urlsplit(href).netloc)
            for entry_id in ("permanent-port-41011-127-0-0-1", "permanent-port-41022-192-0-2-10",
                             "permanent-port-41023-127-0-0-1", "permanent-port-41030-127-0-0-1",
                             "unregistered-socket-501", "lease-port-42020-127-0-0-1-" + instant(-1800)):
                with self.subTest(no_open_link=entry_id):
                    await expect(entry(page, entry_id)).to_be_visible()
                    await expect(entry(page, entry_id).get_by_role("link", name=re.compile(r"^Open "))).to_have_count(0)
                    await expect(entry(page, entry_id).locator(".link-target")).to_have_count(0)

            component = entry(page, "permanent-port-41010-127-0-0-1")
            await expect(component.locator(".port")).to_have_text("41010")
            await expect(component.locator(".bind")).to_have_text(LOOPBACK)
            await expect(component.locator(".entry-name")).to_have_text("web")
            await expect(component.locator(".entry-notes")).to_contain_text("Orchard web · App")
            await expect(component.locator(".entry-facts")).to_contain_text("orchard-web · PID 4100")
            for name in ("Edit orchard component web on port 41010", "Remove component orchard component web on port 41010"):
                await expect(component.get_by_role("button", name=name, exact=True)).to_be_visible()
            await expect(entry(page, "permanent-port-41011-127-0-0-1").locator(".state")).to_have_text("Silent")
            await expect(entry(page, "permanent-port-41012-__1").locator(".state")).to_have_text("Listener unknown")

            single = entry(page, "permanent-port-41020-127-0-0-1")
            await expect(single.locator(".state")).to_have_text(["Listening", "Zone conflict"])
            await expect(single.get_by_role("link", name="legacy-range", exact=True)).to_be_visible()
            for name in ("Add components to beacon", "Edit beacon on port 41020", "Release beacon on port 41020"):
                await expect(single.get_by_role("button", name=name, exact=True)).to_be_visible()

            service = entry(page, "permanent-port-41030-127-0-0-1")
            await expect(service.locator(".entry-notes")).to_contain_text("Harbor database · Service")
            await expect(service.locator(".entry-facts")).to_contain_text("Used by orchard, beacon")
            await expect(service.locator(".entry-facts")).to_contain_text("Container harbor-db-1")
            release = service.get_by_role("button", name="Release harbor-db on port 41030", exact=True)
            await expect(release).to_have_class("button icon-action danger")
            await expect(release.locator("svg")).to_have_attribute("aria-hidden", "true")
            await expect(release.locator(".action-label")).to_have_text("Release")

            stacks = page.locator("#lease-rows")
            for group_id, members in (("beacon-preview", (42020, 42021)), ("atlas-soak", (42030,))):
                with self.subTest(stack=group_id):
                    stack = stacks.locator(".group").filter(has=page.locator(f'[id="stack-group-{group_id}"]'))
                    await expect(stack.locator(".entry")).to_have_count(len(members))
                    for name in (f"Renew stack {group_id}", f"Release stack {group_id}"):
                        await expect(stack.get_by_role("button", name=name, exact=True)).to_be_visible()
                    for port in members:
                        for verb in ("Edit", "Renew", "Release"):
                            await expect(stack.get_by_role("button", name=f"{verb} lease on port {port}", exact=True)).to_be_visible()

            await stacks.get_by_role("button", name="Renew lease on port 42021", exact=True).click()
            dialog = page.get_by_role("dialog")
            await expect(dialog).to_have_accessible_name("Renew lease on port 42021")
            await expect(dialog.locator("#dialog-scope")).to_contain_text("backend")
            await dialog.get_by_role("button", name="Cancel").click()

            listener = entry(page, "unregistered-socket-501")
            await expect(listener.locator(".entry-name")).to_have_text("node")
            await expect(listener.locator(".entry-notes")).to_have_text("Process kind · Third-party")
            await expect(listener.locator(".state")).to_have_text("Listening")
            await expect(listener.get_by_role("button")).to_have_count(2)
            await expect(listener.get_by_role("button", name="Inspect details for unregistered listener on port 43010", exact=True)).to_be_visible()
            await expect(listener.get_by_role("button", name=f"Claim unregistered port 43010 on {LOOPBACK}", exact=True)).to_be_visible()
            await expect(entry(page, "unregistered-socket-502").locator(".entry-name")).to_have_text("Unknown process")

            zone = entry(page, "zone-row-legacy-range")
            await expect(zone.locator(".zone-ranges")).to_have_text("41020, 42000-42009")
            for name in ("Edit zone legacy-range", "Disable zone legacy-range", "Remove zone legacy-range"):
                await expect(zone.get_by_role("button", name=name, exact=True)).to_be_visible()
            await zone.get_by_role("link", name="Port 41020 · beacon claim").click()
            await expect(single).to_be_focused()
            self.assertEqual(writes, [])

    async def test_long_values_are_disclosed_in_both_layouts(self):
        self.responses[ZONES]["zones"].append({
            "label": "long-ranges", "enabled": False, "ports": LONG_RANGES, "reason": "Many ranges",
            "tag": "zone-tag-long",
        })
        self.responses[PORTS]["apps"].append(
            claim(41026, "long-bind", "Long IPv6 bind", bind=LONG_BIND, status="silent"))
        async with self.console_page() as page:
            await self.load(page)
            claimed = entry(page, "permanent-port-41021-0-0-0-0")
            bound = entry(page, "permanent-port-41026-" + LONG_BIND.replace(":", "_"))
            bind = bound.locator(".bind")
            await expect(bind).to_have_text(LONG_BIND)
            shared = entry(page, "permanent-port-41031-127-0-0-1")
            zone = entry(page, "zone-row-long-ranges")
            notes = claimed.locator(".entry-notes")
            facts = shared.locator(".entry-facts")
            ranges = zone.locator(".zone-ranges")
            dependents = ", ".join(LONG_DEPENDENTS)
            await expect(notes).to_contain_text(LONG_SERVICE)
            await expect(notes.locator("bdi").first).to_have_attribute("dir", "auto")
            await expect(facts).to_contain_text(f"Used by {dependents}")
            await expect(facts).to_contain_text(f"Container {LONG_CONTAINER}")
            await expect(ranges).to_have_text(", ".join(LONG_RANGES))
            clipped = "node => node.scrollWidth > node.clientWidth + 1"
            for node in (notes, facts, ranges, bind):
                self.assertFalse(await node.evaluate(clipped))
            # A long bind wraps inside the port column, and the name keeps the wider column.
            self.assertTrue(await bind.evaluate("""node => {
                const port = node.closest('.entry-port'), title = node.closest('.entry').querySelector('.entry-title');
                const own = node.getBoundingClientRect(), column = port.getBoundingClientRect();
                return node.offsetHeight > 1.5 * parseFloat(getComputedStyle(node).lineHeight) &&
                    own.right <= column.right + 1 && title.offsetWidth > port.offsetWidth;
            }"""))
            # A long range list does not narrow the zone's name: the name keeps
            # the card's full content width and one line.
            name = zone.locator(".entry-name")
            await expect(name).to_have_text("long-ranges")
            self.assertTrue(await name.evaluate("""node => {
                const card = node.closest('.entry'), style = getComputedStyle(card);
                const inner = card.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
                // Layout sizes: the Cards transform does not scale them.
                return Math.abs(node.offsetWidth - inner) < 1 &&
                    node.offsetHeight < 1.5 * parseFloat(getComputedStyle(node).lineHeight);
            }"""))

            await page.get_by_role("button", name="List", exact=True).click()
            for node, owner, opener in (
                (notes, claimed, "Edit long-values on port 41021"),
                (facts, shared, "Edit long-dependents on port 41031"),
                (ranges, zone, "Edit zone long-ranges"),
                (bind, bound, "Edit long-bind on port 41026"),
            ):
                with self.subTest(value=await owner.get_attribute("id")):
                    await page.mouse.move(0, 0)
                    await page.locator("#screen-title").click()
                    await expect(node).to_have_css("text-overflow", "ellipsis")
                    self.assertTrue(await node.evaluate(clipped))
                    await owner.get_by_role("button", name=opener, exact=True).focus()
                    await expect(node).to_have_css("white-space", "normal")
                    self.assertFalse(await node.evaluate(clipped))
                    await expect(node).to_be_in_viewport()

    async def test_list_disclosure_keeps_lower_controls_in_place(self):
        # A focused List row discloses its long values without moving the rows
        # below it, so a pointer click on a lower row's control opens its dialog.
        top = "node => node.getBoundingClientRect().top + window.scrollY"
        height = "node => node.getBoundingClientRect().height"
        # The Console shows the long service in the notes; the Apps screen names the entry by it.
        for screen, path, long_value, opener, title in (
            ("console", "", ".entry-notes", "Edit lan-only on port 41022",
             "Edit claim on port 41022 · Bound to one interface"),
            ("apps", APPS_SCREEN, ".entry-name", "Edit malformed-web on port 41023",
             "Edit claim on port 41023 · Unsupported web scheme"),
        ):
            with self.subTest(screen=screen):
                async with self.console_page() as page:
                    await self.load(page, path=path)
                    await page.get_by_role("button", name="List", exact=True).click()
                    claimed = entry(page, "permanent-port-41021-0-0-0-0")
                    notes = claimed.locator(long_value)
                    lower = page.get_by_role("button", name=opener, exact=True)
                    await claimed.scroll_into_view_if_needed()
                    before = (await claimed.evaluate(height), await lower.evaluate(top))
                    await notes.click()
                    await expect(claimed).to_be_focused()
                    await expect(notes).to_have_css("white-space", "normal")
                    self.assertGreater(await notes.evaluate("node => node.scrollHeight"),
                                       2 * await notes.evaluate("node => parseFloat(getComputedStyle(node).lineHeight)"))
                    self.assertEqual((await claimed.evaluate(height), await lower.evaluate(top)), before)
                    await lower.click()
                    dialog = page.get_by_role("dialog")
                    await expect(dialog).to_have_accessible_name(title)
                    await dialog.get_by_role("button", name="Cancel").click()
                    await expect(lower).to_be_focused()

    async def test_stale_page_outlines_panels_but_not_the_cards_grid(self):
        async with self.console_page() as page:
            await self.load(page)

            async def unavailable(route):
                await route.fulfill(status=503, json={"error": {"message": "Service unavailable"}})

            await page.route(f"{self.troll.origin}{SNAPSHOT}", unavailable)
            await page.get_by_role("button", name="Refresh now").click()
            await expect(page.locator("#registry-rows")).to_have_class(re.compile(r"\bstale\b"))
            borders = """selector => [...document.querySelectorAll(selector)].filter(node => node.offsetParent)
                .map(node => getComputedStyle(node)).map(style => `${style.borderTopStyle} ${style.borderTopWidth}`)"""
            grids = await page.evaluate(borders, "#registry-rows .entries")
            self.assertGreater(len(grids), 0)
            self.assertEqual(set(grids), {"none 0px"})
            self.assertEqual(set(await page.evaluate(borders, "#registry-rows .entry")), {"dashed 1px"})
            await page.get_by_role("button", name="List", exact=True).click()
            self.assertEqual(set(await page.evaluate(borders, "#registry-rows .entries")), {"dashed 1px"})

    async def test_list_shows_lease_urgency_ahead_of_owners_and_zone_links(self):
        owners = [(5101, "crowded-listener-" + "a" * 40), (5102, "crowded-listener-" + "b" * 40)]
        crowded = lease(42019, "atlas", "Crowded", leased=-3300, expires=240, status="listening",
                        listeners=[socket(42019, "s42019", owners=owners)])
        self.responses[PORTS]["leases"].append(crowded)
        zones = self.responses[ZONES]
        zones["zones"].append({"label": "crowded-zone-with-a-long-label", "enabled": True, "ports": ["42019"],
                               "reason": "Crowded", "tag": "zone-tag-crowded"})
        for label in ("legacy-range", "crowded-zone-with-a-long-label"):
            zones["conflicts"].append({"label": label, "tier": "lease", "port": 42019, "project": "atlas"})
        for width in (1280, NARROWEST_LIST_WIDTH):
            with self.subTest(width=width):
                async with self.console_page() as page:
                    await page.set_viewport_size({"width": width, "height": 900})
                    await self.load(page)
                    await page.get_by_role("button", name="List", exact=True).click()
                    await page.mouse.move(0, 0)
                    node = entry(page, f"lease-port-42019-127-0-0-1-{crowded['leased_at']}")
                    # The row is still one line: the narrow-screen layout has not started.
                    await expect(node).to_have_css("grid-template-areas", '"port title facts actions"')
                    facts = node.locator(".entry-facts")
                    await expect(facts.locator("a.row-note")).to_have_count(2)
                    await expect(facts.locator(":scope > .state-line .state")).to_have_text(
                        ["Listening", "Zone conflict"])
                    urgency = facts.locator(".expiry .state")
                    await expect(urgency).to_have_text("Expires within 5 minutes")
                    await expect(urgency).to_be_visible()
                    # The facts line is clipped, and the urgency pill ends inside it.
                    self.assertTrue(await facts.evaluate("node => node.scrollWidth > node.clientWidth + 1"))
                    self.assertTrue(await urgency.evaluate("""node => {
                        const box = node.closest('.entry-facts').getBoundingClientRect();
                        const own = node.getBoundingClientRect();
                        return own.width > 0 && own.left >= box.left && own.right <= box.right;
                    }"""))

    async def test_lease_expiry_and_meter_edges(self):
        self.responses[PORTS]["leases"] += [
            lease(42040, "atlas", "Exactly two hours", leased=-3600, expires=7200),
            lease(42041, "atlas", "Just over two hours", leased=-3600, expires=7230),
        ]
        async with self.console_page() as page:
            await self.load(page)
            leases = {row["port"]: row for row in self.responses[PORTS]["leases"]}

            def lease_entry(port):
                return entry(page, f"lease-port-{port}-127-0-0-1-{leases[port]['leased_at']}")

            for port, pills, total, remaining, warm in (
                (42010, ["Expires within 5 minutes"], 3540, 240, True),
                (42011, ["Expiring soon"], 3600, 300, False),
                (42012, ["Expiring soon"], 7200, 3600, False),
                (42013, ["Overdue"], 3540, 0, False),
                (42014, ["Reclaimable"], 6600, 0, False),
                (42015, ["Lease state unknown", "Expiring soon"], 1200, 600, False),
                (42016, ["Expiring soon"], None, None, False),
                (42017, ["Lease state unknown", "Expires within 5 minutes"], 840, 240, True),
                (42040, ["Expiring soon"], 10800, 7200, False),
                (42041, [], 10830, 7230, False),
            ):
                with self.subTest(lease=port):
                    node = lease_entry(port)
                    expiry = node.locator(".expiry")
                    if pills:
                        await expect(expiry.locator(".state")).to_have_text(pills)
                    else:
                        # Every pill in the entry: the listener state alone.
                        await expect(node.locator(".entry-facts .state")).to_have_text(["Silent"])
                    time = expiry.locator("time")
                    await expect(time).to_have_text(leases[port]["expires_at"])
                    await expect(time).to_have_attribute("datetime", leases[port]["expires_at"])
                    meter = expiry.get_by_role("meter")
                    if total is None:
                        await expect(meter).to_have_count(0)
                        await expect(expiry).to_contain_text("Time remaining unavailable")
                        continue
                    await expect(meter).to_have_accessible_name(f"Time remaining on lease on port {port}")
                    self.assertEqual(await meter.evaluate("node => [node.min, node.max, node.value]"),
                                     [0, total, remaining])
                    if warm:
                        await expect(meter).to_have_class("lease-meter warm")
                    else:
                        await expect(meter).to_have_class("lease-meter")

            # The next render recalculates from the clock: 5:00 becomes 4:55 and turns warm.
            await self.poll(page)
            meter = lease_entry(42011).get_by_role("meter")
            await expect(meter).to_have_class("lease-meter warm")
            self.assertEqual(await meter.evaluate("node => node.value"), 295)
            await expect(lease_entry(42011).locator(".expiry .state")).to_have_text("Expires within 5 minutes")
            # Past expiry the meter empties. Only the core's lease state labels it overdue.
            await page.clock.run_for(POLL_INTERVAL_MS * 61)
            await expect(lease_entry(42010).locator(".expiry .state")).to_have_count(0)
            meter = lease_entry(42010).get_by_role("meter")
            await expect(meter).to_have_class("lease-meter")
            self.assertEqual(await meter.evaluate("node => node.value"), 0)

    async def test_entry_focus_survives_a_poll(self):
        async with self.console_page() as page:
            await self.load(page)
            beacon = entry(page, "permanent-port-41020-127-0-0-1")
            await entry(page, "zone-row-legacy-range").get_by_role("link", name="Port 41020 · beacon claim").click()
            await expect(beacon).to_be_focused()
            await page.evaluate("() => { window.focusedBeforePoll = document.activeElement; }")
            await self.poll(page)
            await expect(beacon).to_be_focused()
            self.assertFalse(await page.evaluate("() => window.focusedBeforePoll.isConnected"))

            # In List a click on a row's text focuses the row and discloses its values.
            await page.get_by_role("button", name="List", exact=True).click()
            claimed = entry(page, "permanent-port-41021-0-0-0-0")
            notes = claimed.locator(".entry-notes")
            clipped = "node => node.scrollWidth > node.clientWidth + 1"
            self.assertTrue(await notes.evaluate(clipped))
            await notes.click()
            await expect(claimed).to_be_focused()
            await expect(notes).to_have_css("white-space", "normal")
            await self.poll(page)
            await expect(claimed).to_be_focused()
            await expect(notes).to_have_css("white-space", "normal")
            self.assertFalse(await notes.evaluate(clipped))

    async def test_list_keeps_the_match_marker_visible(self):
        async with self.console_page() as page:
            await self.load(page)
            await page.get_by_label("Listener", exact=True).select_option("listening")
            await page.get_by_role("button", name="List", exact=True).click()
            component = entry(page, "permanent-port-41010-127-0-0-1")
            await expect(component).to_have_class(re.compile(r"^entry(?: entry-[a-z-]+)? match$"))
            marker = component.locator(".entry-notes .match-note")
            await expect(marker).to_have_text("Matches filter")
            # The marker ends inside the notes box, before any ellipsis.
            self.assertTrue(await marker.evaluate("""node => {
                const box = node.parentElement.getBoundingClientRect();
                const own = node.getBoundingClientRect();
                return own.width > 0 && own.left >= box.left && own.right <= box.right;
            }"""))

    async def test_keyboard_focus_after_poll_modal_close_and_target_removal(self):
        async with self.console_page() as page:
            await self.load(page)
            edit = page.get_by_role("button", name="Edit beacon on port 41020", exact=True)
            await edit.focus()
            await page.evaluate("() => { window.focusedBeforePoll = document.activeElement; }")
            await self.poll(page)
            await expect(edit).to_be_focused()
            self.assertFalse(await page.evaluate("() => window.focusedBeforePoll.isConnected"))

            await page.keyboard.press("Enter")
            dialog = page.get_by_role("dialog")
            await expect(dialog).to_be_visible()
            await page.keyboard.press("Escape")
            await expect(dialog).to_be_hidden()
            await expect(edit).to_be_focused()

            await page.get_by_role("button", name="List", exact=True).click()
            renew = page.get_by_role("button", name="Renew lease on port 42012", exact=True)
            await renew.focus()
            await page.keyboard.press("Enter")
            await expect(dialog).to_have_accessible_name("Renew lease on port 42012")
            await dialog.get_by_role("button", name="Cancel").click()
            await expect(renew).to_be_focused()

            self.responses[PORTS]["leases"] = [
                row for row in self.responses[PORTS]["leases"] if row["port"] != 42012]
            await self.poll(page)
            await expect(renew).to_have_count(0)
            await expect(page.locator("#leases-heading")).to_be_focused()

    async def test_apps_screen_deep_link_back_forward_and_keyboard(self):
        server_members(self.responses)
        async with self.console_page() as page:
            await self.load(page, path=APPS_SCREEN)
            console_link = page.get_by_role("link", name="Console", exact=True)
            apps_link = page.get_by_role("link", name="Apps and local ports", exact=True)
            heading = page.locator("#screen-title")

            async def expect_screen(name):
                apps = name == "apps"
                await expect(heading).to_have_text("Apps and local ports" if apps else "Port registry")
                await expect(page).to_have_title("Apps and local ports · Troll console" if apps else "Troll console")
                current, other = (apps_link, console_link) if apps else (console_link, apps_link)
                await expect(current).to_have_attribute("aria-current", "page")
                await expect(other).not_to_have_attribute("aria-current", "page")
                for selector in ("#apps-screen",) if apps else ("#console-screen", "#sweep"):
                    await expect(page.locator(selector)).to_be_visible()
                for selector in ("#console-screen", "#sweep") if apps else ("#apps-screen",):
                    await expect(page.locator(selector)).to_be_hidden()
                # Only the active screen holds entries.
                rendered = "#project-rows, #no-claim-rows" if apps else "#app-groups, #lease-rows, #zone-rows"
                empty = "#app-groups, #lease-rows, #zone-rows" if apps else "#project-rows, #no-claim-rows"
                self.assertGreater(await page.locator(f":is({rendered}) .entry").count(), 0)
                await expect(page.locator(f":is({empty}) > *")).to_have_count(0)
                self.assertEqual(await page.evaluate(UNIQUE_IDENTIFIERS) | {"controls": 0},
                                 {"ids": 0, "keys": 0, "controls": 0})
                self.assertEqual(await page.evaluate(INLINE_ATTRIBUTES), [])

            await expect_screen("apps")
            self.assertEqual(await apps_link.get_attribute("href"), APPS_SCREEN)
            self.assertEqual(await console_link.get_attribute("href"), "/?screen=console")
            await expect(project(page, "orchard")).to_be_visible()
            await expect(page.locator("#no-claim").get_by_role("heading", name="No claim")).to_be_visible()

            await page.evaluate(COUNT_ROUTING)
            requests = []
            page.on("request", lambda request: requests.append(request.url))
            # The keyboard switches screens in place, with a history entry, against the snapshot.
            await console_link.focus()
            await page.keyboard.press("Enter")
            await expect_screen("console")
            self.assertEqual(page.url, self.troll.origin + "/?screen=console")
            await expect(console_link).to_be_focused()
            await page.keyboard.press("Tab")
            await expect(apps_link).to_be_focused()
            await page.keyboard.press("Enter")
            await expect_screen("apps")
            self.assertEqual(page.url, self.troll.origin + APPS_SCREEN)
            self.assertEqual(await page.evaluate("() => window.routed"), 2)

            await page.go_back()
            await expect_screen("console")
            self.assertEqual(page.url, self.troll.origin + "/?screen=console")
            await page.go_back()
            await expect_screen("apps")
            self.assertEqual(page.url, self.troll.origin + APPS_SCREEN)
            await page.go_forward()
            await expect_screen("console")
            # One popstate listener: each traversal routes once.
            self.assertEqual(await page.evaluate("() => window.routed"), 5)
            self.assertEqual(requests, [])

            # Back or Forward keeps focus on the same control identity when the
            # other screen has it, and otherwise moves it to the main region.
            edit = page.get_by_role("button", name="Edit beacon on port 41020", exact=True)
            await apps_link.click()
            await expect_screen("apps")
            await edit.focus()
            await page.go_back()
            await expect_screen("console")
            await expect(edit).to_be_focused()
            await page.go_forward()
            await expect_screen("apps")
            await expect(edit).to_be_focused()
            await page.get_by_role("button", name="Release app beacon", exact=True).focus()
            await page.go_back()
            await expect_screen("console")
            await expect(page.locator("#console")).to_be_focused()

        with self.subTest(deep_link="project fragment"):
            async with self.console_page() as page:
                await self.load(page, path=APPS_SCREEN + "#apps-project-beacon")
                beacon = project(page, "beacon")
                await expect(beacon.get_by_role("heading", name="beacon", exact=True)).to_be_focused()
                await expect(beacon.get_by_role("heading", name="beacon", exact=True)).to_be_in_viewport()

        with self.subTest(deep_link="unknown screen"):
            async with self.console_page() as page:
                await self.load(page, path="/?screen=other#nothing-here")
                await expect(page.locator("#screen-title")).to_have_text("Port registry")
                await expect(page.locator("#apps-screen")).to_be_hidden()

    async def test_apps_project_with_claims_and_leases_scopes_release_app(self):
        server_members(self.responses)
        async with self.console_page() as page:
            writes = mutations_from(page)
            await self.load(page, path=APPS_SCREEN)
            beacon = project(page, "beacon")
            await expect(beacon.locator(":scope > .group-head .small")).to_have_text("1 claim · 2 leases · 1 listening")
            claims = beacon.get_by_role("group", name="Claims", exact=True)
            leases = beacon.get_by_role("group", name="Leases", exact=True)
            # A project's parts are groups, not landmarks: only the project is a region.
            await expect(beacon.get_by_role("region")).to_have_count(0)
            await expect(claims.locator(".entry")).to_have_count(1)
            await expect(claims.locator('[id="permanent-port-41020-127-0-0-1"]')).to_be_visible()
            stack = leases.locator(".group").filter(has=page.locator('[id="stack-group-beacon-preview"]'))
            await expect(stack.get_by_role("heading", level=5)).to_have_text("beacon-preview")
            await expect(stack.locator(".entry")).to_have_count(2)
            for name in ("Renew stack beacon-preview", "Release stack beacon-preview"):
                await expect(stack.get_by_role("button", name=name, exact=True)).to_be_visible()
            header = beacon.locator(":scope > .group-head")
            await expect(header.get_by_role("button")).to_have_count(2)
            release = header.get_by_role("button", name="Release app beacon", exact=True)
            await expect(release).to_have_class("button icon-action danger")
            await expect(header.get_by_role("button", name="Add components to beacon", exact=True)).to_be_visible()

            await release.click()
            dialog = page.get_by_role("dialog")
            await expect(dialog).to_have_accessible_name("Release app beacon")
            await expect_release_description(
                dialog, f"Remove 1 claim for beacon from the registry. {LISTED_PORTS_EFFECT}")
            listed = dialog.locator("#dialog-scope > ul > li")
            await expect(listed).to_have_count(1)
            await expect(listed).to_contain_text("Port 41020 (")
            await expect(dialog.get_by_label("Type beacon to confirm", exact=True)).to_be_focused()
            await dialog.get_by_role("button", name="Cancel").click()
            await expect(release).to_be_focused()

            # A project with only leases has no app-wide action.
            atlas = project(page, "atlas")
            await expect(atlas.locator(":scope > .group-head .small")).to_have_text("9 leases · 0 listening")
            await expect(atlas.get_by_role("group", name="Claims", exact=True)).to_have_count(0)
            await expect(atlas.locator(":scope > .group-head").get_by_role("button")).to_have_count(0)
            await expect(atlas.get_by_role("button", name=re.compile(r"^(Release app|Add components)"))).to_have_count(0)
            solo = entry(page, "lease-port-42012-127-0-0-1-" + instant(-3600))
            await expect(solo.locator(".entry-name")).to_have_text("One hour")
            await expect(solo).to_have_accessible_name("One hour lease on port 42012")
            for verb in ("Edit", "Renew", "Release"):
                await expect(solo.get_by_role("button", name=f"{verb} lease on port 42012", exact=True)).to_be_visible()
            await expect(atlas.get_by_role("button", name="Release stack atlas-soak", exact=True)).to_be_visible()

            listener = entry(page, "unregistered-socket-501")
            await expect(page.locator("#no-claim-rows").locator('[id="unregistered-socket-501"]')).to_be_visible()
            await expect(listener.get_by_role("button", name=f"Claim unregistered port 43010 on {LOOPBACK}", exact=True)).to_be_visible()
            self.assertEqual(writes, [])

    async def test_apps_group_filter_keeps_context_and_marks_matches(self):
        server_members(self.responses)
        async with self.console_page() as page:
            await self.load(page, path=APPS_SCREEN)
            listener = page.get_by_label("Listener", exact=True)
            await listener.select_option("listening")
            orchard = project(page, "orchard")
            await expect(orchard.locator(".entry")).to_have_count(3)
            web = entry(page, "permanent-port-41010-127-0-0-1")
            await expect(web).to_have_class(re.compile(r"^entry(?: entry-[a-z-]+)? match$"))
            await expect(web.locator(".match-note")).to_have_text("Matches filter")
            for context in ("permanent-port-41011-127-0-0-1", "permanent-port-41012-__1"):
                await expect(entry(page, context)).to_have_class(re.compile(r"^entry(?: entry-[a-z-]+)?$"))
                await expect(entry(page, context).locator(".match-note")).to_have_count(0)
            beacon = project(page, "beacon")
            await expect(beacon.locator(".entry")).to_have_count(3)
            await expect(beacon.locator(".entry.match")).to_have_count(1)
            await expect(project(page, "atlas")).to_have_count(0)
            await expect(project(page, "lan-only")).to_have_count(1)
            await expect(project(page, "wildcard")).to_have_count(0)

            await listener.select_option("silent")
            atlas = project(page, "atlas")
            await expect(atlas.locator(".entry")).to_have_count(9)
            await expect(atlas.locator(".entry.match")).to_have_count(9)
            await expect(beacon.locator(".entry.match")).to_have_count(2)
            await expect(entry(page, "permanent-port-41020-127-0-0-1")).to_have_class(re.compile(r"^entry(?: entry-[a-z-]+)?$"))

            await page.get_by_role("button", name="Zone conflicts").click()
            await expect(page.locator("#project-rows .panel.empty")).to_have_text("No matching entries.")
            await listener.select_option("all")
            await expect(project(page, "beacon").locator(".entry.match")).to_have_count(1)
            await expect(page.locator("#project-rows section.project")).to_have_count(1)

    async def test_apps_stack_component_and_zone_jumps_reach_their_identity(self):
        server_members(self.responses)
        component_conflict = {"label": "legacy-range", "tier": "permanent", "port": 41011, "project": "orchard"}
        self.responses[ZONES]["conflicts"].append(component_conflict)
        async with self.console_page() as page:
            writes = mutations_from(page)
            requests = []
            await self.load(page)
            page.on("request", lambda request: requests.append(request.url))
            with self.subTest(jump="component, zone list on Console"):
                zone = entry(page, "zone-row-legacy-range")
                await zone.get_by_role("link", name="Port 41011 · orchard claim").click()
                await expect(entry(page, "permanent-port-41011-127-0-0-1")).to_be_focused()
                self.assertEqual(page.url, self.troll.origin + "/?screen=console")

            with self.subTest(jump="stack, Console to Apps"):
                link = page.get_by_role("link", name="Show in Apps: stack beacon-preview", exact=True)
                self.assertEqual(await link.get_attribute("href"), APPS_SCREEN + "#stack-group-beacon-preview")
                await link.click()
                await expect(page.locator("#screen-title")).to_have_text("Apps and local ports")
                heading = project(page, "beacon").locator('[id="stack-group-beacon-preview"]')
                await expect(heading).to_be_focused()
                self.assertEqual(page.url, self.troll.origin + APPS_SCREEN + "#stack-group-beacon-preview")
                await page.go_back()
                await expect(page.locator("#screen-title")).to_have_text("Port registry")

            with self.subTest(jump="project, Console to Apps"):
                await page.get_by_role("link", name="Show in Apps: orchard", exact=True).click()
                await expect(project(page, "orchard").get_by_role("heading", name="orchard", exact=True)).to_be_focused()

            with self.subTest(jump="zone, Apps to Console, clearing a filter"):
                # Under "Listener unknown" no conflicting allocation matches, so the
                # Console hides the zone until the jump clears the filter.
                await page.get_by_label("Listener", exact=True).select_option("unknown")
                await expect(project(page, "beacon")).to_have_count(0)
                link = entry(page, "permanent-port-41011-127-0-0-1").get_by_role("link", name="legacy-range", exact=True)
                self.assertEqual(await link.get_attribute("href"), "/?screen=console#zone-row-legacy-range")
                await link.click()
                await expect(page.locator("#screen-title")).to_have_text("Port registry")
                await expect(entry(page, "zone-row-legacy-range")).to_be_focused()
                await expect(page.get_by_label("Listener", exact=True)).to_have_value("all")
                self.assertEqual(page.url, self.troll.origin + "/?screen=console#zone-row-legacy-range")
            # Jumps navigate and focus only: no read and no write.
            self.assertEqual(requests, [])
            self.assertEqual(writes, [])

        with self.subTest(jump="component, deep link on Apps"):
            async with self.console_page() as page:
                await self.load(page, path=APPS_SCREEN + "#permanent-port-41011-127-0-0-1")
                component = project(page, "orchard").locator('[id="permanent-port-41011-127-0-0-1"]')
                await expect(component).to_be_focused()
                await expect(component.locator(".entry-name")).to_have_text("worker")

    async def test_apps_project_names_cannot_repeat_a_static_id(self):
        server_members(self.responses)
        ports = self.responses[PORTS]
        # "rows" once gave the project heading the ID of the #project-rows container,
        # and "screen" would give "apps-screen" under a bare "apps-" prefix.
        for port, name in ((41050, "rows"), (41051, "screen"), (41052, "heading")):
            ports["apps"].append(claim(port, name, f"Project {name}", component="web"))
        server_members(self.responses)
        async with self.console_page() as page:
            await self.load(page, path=APPS_SCREEN)
            self.assertEqual(await page.evaluate(UNIQUE_IDENTIFIERS) | {"controls": 0},
                             {"ids": 0, "keys": 0, "controls": 0})
            for name in ("rows", "screen", "heading"):
                with self.subTest(project=name):
                    region = project(page, name)
                    await expect(region).to_have_count(1)
                    await expect(region).to_have_accessible_name(name)
                    await expect(region.locator(".entry")).to_have_count(1)
            await expect(page.locator("#project-rows")).to_have_count(1)
            await expect(page.locator("#apps-screen")).to_have_count(1)

            await page.get_by_role("link", name="Console", exact=True).click()
            self.assertEqual((await page.evaluate(UNIQUE_IDENTIFIERS))["ids"], 0)
            link = page.get_by_role("link", name="Show in Apps: rows", exact=True)
            self.assertEqual(await link.get_attribute("href"), APPS_SCREEN + "#apps-project-rows")
            await link.click()
            heading = project(page, "rows").get_by_role("heading", name="rows", exact=True)
            await expect(heading).to_be_focused()

        async with self.console_page() as page:
            await self.load(page, path=APPS_SCREEN + "#apps-project-rows")
            await expect(project(page, "rows").get_by_role("heading", name="rows", exact=True)).to_be_focused()

    async def test_a_fragment_that_names_nothing_keeps_filters_and_focus(self):
        server_members(self.responses)
        async with self.console_page() as page:
            await self.load(page)
            await page.get_by_role("link", name="Show in Apps: stack beacon-preview", exact=True).click()
            await expect(project(page, "beacon").locator('[id="stack-group-beacon-preview"]')).to_be_focused()
            await page.get_by_role("link", name="Console", exact=True).click()
            await expect(page.locator("#screen-title")).to_have_text("Port registry")
            # The stack is released elsewhere; the history entry still names it.
            ports = self.responses[PORTS]
            ports["leases"] = [row for row in ports["leases"] if row.get("group") != "beacon-preview"]
            await self.poll(page)
            listener = page.get_by_label("Listener", exact=True)
            await listener.select_option("silent")
            edit = page.get_by_role("button", name="Edit lease on port 42012", exact=True)
            await edit.focus()
            await page.go_back()
            await expect(page.locator("#screen-title")).to_have_text("Apps and local ports")
            self.assertTrue(page.url.endswith("#stack-group-beacon-preview"))
            await expect(page.locator('[id="stack-group-beacon-preview"]')).to_have_count(0)
            await expect(listener).to_have_value("silent")
            await expect(edit).to_be_focused()
            await expect(project(page, "atlas").locator(".entry.match").first).to_be_visible()

            # A fragment naming an element outside the registry leaves the filters.
            # (Chromium's own fragment navigation then moves focus; troll does not.)
            await page.evaluate("() => { location.hash = 'drift-filters'; }")
            await expect(page).to_have_url(re.compile(r"#drift-filters$"))
            await expect(listener).to_have_value("silent")
            await expect(project(page, "atlas").locator(".entry.match").first).to_be_visible()

            # A target that exists but is filtered out still clears the filters.
            await page.evaluate("() => { location.hash = 'permanent-port-41020-127-0-0-1'; }")
            await expect(entry(page, "permanent-port-41020-127-0-0-1")).to_be_focused()
            await expect(listener).to_have_value("all")

    async def test_group_headings_keep_focus_across_a_poll(self):
        server_members(self.responses)
        remember = "() => { window.focusedBeforePoll = document.activeElement; }"
        replaced = "() => !window.focusedBeforePoll.isConnected"
        async with self.console_page() as page:
            await self.load(page)
            await page.get_by_role("link", name="Show in Apps: stack beacon-preview", exact=True).click()
            heading = project(page, "beacon").locator('[id="stack-group-beacon-preview"]')
            await expect(heading).to_be_focused()
            await page.evaluate(remember)
            await self.poll(page)
            await expect(heading).to_be_focused()
            self.assertTrue(await page.evaluate(replaced))

        async with self.console_page() as page:
            await self.load(page, path="/?screen=console#app-group-orchard")
            heading = page.locator("#app-groups").locator('[id="app-group-orchard"]')
            await expect(heading).to_be_focused()
            await page.evaluate(remember)
            await self.poll(page)
            await expect(heading).to_be_focused()
            self.assertTrue(await page.evaluate(replaced))

    async def test_back_and_forward_from_a_hidden_static_control_focus_the_main_region(self):
        server_members(self.responses)
        async with self.console_page() as page:
            await self.load(page)
            heading = page.locator("#screen-title")
            apps_link = page.get_by_role("link", name="Apps and local ports", exact=True)
            await apps_link.click()
            await expect(heading).to_have_text("Apps and local ports")
            # Preview sweep is outside the registry rows; Reserve app is a static control inside them.
            for name in ("Preview sweep", "Reserve app"):
                with self.subTest(control=name):
                    await page.go_back()
                    await expect(heading).to_have_text("Port registry")
                    control = page.get_by_role("button", name=name, exact=True)
                    await control.focus()
                    await expect(control).to_be_focused()
                    await page.go_forward()
                    await expect(heading).to_have_text("Apps and local ports")
                    await expect(page.locator("#console")).to_be_focused()

    async def test_app_wide_actions_keep_focus_across_back_and_forward(self):
        server_members(self.responses)
        for name in ("Release app orchard", "Add components to orchard", "Add components to beacon"):
            with self.subTest(action=name):
                async with self.console_page() as page:
                    await self.load(page)
                    heading = page.locator("#screen-title")
                    await page.get_by_role("link", name="Apps and local ports", exact=True).click()
                    await expect(heading).to_have_text("Apps and local ports")
                    action = page.get_by_role("button", name=name, exact=True)
                    await action.focus()
                    await page.go_back()
                    await expect(heading).to_have_text("Port registry")
                    await expect(action).to_be_focused()
                    await page.go_forward()
                    await expect(heading).to_have_text("Apps and local ports")
                    await expect(action).to_be_focused()

    async def test_back_under_an_open_dialog_waits_for_it_to_close(self):
        server_members(self.responses)
        async with self.console_page() as page:
            writes = mutations_from(page)
            await self.load(page, path="/?screen=console#zone-row-legacy-range")
            zone = entry(page, "zone-row-legacy-range")
            await expect(zone).to_be_focused()
            await page.get_by_role("link", name="Apps and local ports", exact=True).click()
            heading = page.locator("#screen-title")
            await expect(heading).to_have_text("Apps and local ports")

            # Back under an open draft keeps the screen and the draft until close.
            edit = project(page, "beacon").get_by_role("button", name="Edit beacon on port 41020", exact=True)
            await edit.click()
            dialog = page.get_by_role("dialog")
            await expect(dialog).to_have_accessible_name("Edit claim on port 41020 · Beacon dashboard")
            service = dialog.get_by_label("Service description", exact=True)
            await service.fill("Draft kept across Back")
            await page.go_back()
            self.assertTrue(page.url.endswith("/?screen=console#zone-row-legacy-range"))
            await expect(dialog).to_be_visible()
            await expect(heading).to_have_text("Apps and local ports")
            await expect(project(page, "beacon")).to_be_visible()
            await expect(service).to_have_value("Draft kept across Back")
            # Cancel applies the address: the Console, and its fragment target takes focus.
            await dialog.get_by_role("button", name="Cancel").click()
            await expect(dialog).to_be_hidden()
            await expect(heading).to_have_text("Port registry")
            await expect(page.locator("#apps-screen")).to_be_hidden()
            await expect(zone).to_be_focused()
            # The target is used once: a later poll leaves focus where the operator put it.
            other = page.get_by_role("button", name="Edit beacon on port 41020", exact=True)
            await other.focus()
            await self.poll(page)
            await expect(other).to_be_focused()

            # Without a fragment, focus goes to the opener's identity on the new screen.
            apps_link = page.get_by_role("link", name="Apps and local ports", exact=True)
            await apps_link.click()
            await page.get_by_role("link", name="Console", exact=True).click()
            await apps_link.click()
            await expect(heading).to_have_text("Apps and local ports")
            await project(page, "beacon").get_by_role("button", name="Edit beacon on port 41020", exact=True).click()
            await expect(dialog).to_be_visible()
            await page.go_back()
            self.assertEqual(page.url, self.troll.origin + "/?screen=console")
            await expect(heading).to_have_text("Apps and local ports")
            await dialog.get_by_role("button", name="Cancel").click()
            await expect(heading).to_have_text("Port registry")
            await expect(other).to_be_focused()
            # An opener with no counterpart on the new screen hands focus to the main region.
            await page.go_forward()
            await expect(heading).to_have_text("Apps and local ports")
            await project(page, "beacon").get_by_role("button", name="Release app beacon", exact=True).click()
            await expect(dialog).to_be_visible()
            await page.go_back()
            await expect(heading).to_have_text("Apps and local ports")
            await dialog.get_by_role("button", name="Cancel").click()
            await expect(heading).to_have_text("Port registry")
            await expect(page.locator("#console")).to_be_focused()
            self.assertEqual(writes, [])

    async def test_apps_keeps_rows_that_arrive_between_reads(self):
        server_members(self.responses)
        ports = self.responses[PORTS]
        # Claimed after the /apps read: present in /ports only.
        ports["apps"].append(claim(41013, "orchard", "Orchard cache", component="cache", status="silent"))
        ports["apps"].append(claim(41040, "fresh", "Fresh app", component="web", status="silent"))
        # Claimed after the /ports read: present in the /apps member set only.
        orchard_app, = (app for app in self.responses[APPS]["apps"] if app["app"] == "orchard")
        orchard_app["entries"] = [*orchard_app["entries"],
                                  claim(41014, "orchard", "Orchard queue", component="queue", status=None)]
        async with self.console_page() as page:
            await self.load(page, path=APPS_SCREEN)
            orchard = project(page, "orchard")
            await expect(orchard.locator(".entry")).to_have_count(4)
            for port in (41010, 41011, 41013):
                await expect(page.locator(f'[id="permanent-port-{port}-127-0-0-1"]')).to_have_count(1)
            await expect(page.locator('[id="permanent-port-41014-127-0-0-1"]')).to_have_count(0)
            self.assertEqual((await page.evaluate(UNIQUE_IDENTIFIERS))["ids"], 0)
            # Release app confirms the server's member set, which the tag guards.
            await orchard.get_by_role("button", name="Release app orchard", exact=True).click()
            dialog = page.get_by_role("dialog")
            listed = dialog.locator("#dialog-scope > ul > li")
            await expect(listed).to_have_count(4)
            for port in (41010, 41011, 41012, 41014):
                await expect(listed.filter(has_text=f"Port {port} (")).to_have_count(1)
            await expect(listed.filter(has_text="Port 41013 (")).to_have_count(0)
            await dialog.get_by_role("button", name="Cancel").click()

            # A project not yet in /apps keeps its row and offers no app release.
            fresh = project(page, "fresh")
            await expect(fresh.locator('[id="permanent-port-41040-127-0-0-1"]')).to_be_visible()
            await expect(fresh.get_by_role("button", name="Add components to fresh", exact=True)).to_be_visible()
            await expect(fresh.get_by_role("button", name="Release app fresh", exact=True)).to_have_count(0)

            await page.get_by_role("link", name="Console", exact=True).click()
            group = page.locator("#app-groups").get_by_role("article", name="orchard", exact=True)
            await expect(group.locator(".entry")).to_have_count(4)
            await expect(page.locator('[id="permanent-port-41013-127-0-0-1"]')).to_have_count(1)
            await expect(page.locator('[id="permanent-port-41040-127-0-0-1"]')).to_have_count(1)
            self.assertEqual((await page.evaluate(UNIQUE_IDENTIFIERS))["ids"], 0)
            # The Console offers Release app on the same terms as Apps: only
            # for a project that /apps lists.
            await expect(group.get_by_role("button", name="Release app orchard", exact=True)).to_have_count(1)
            fresh_group = page.locator("#app-groups").get_by_role("article", name="fresh", exact=True)
            await expect(fresh_group.locator('[id="permanent-port-41040-127-0-0-1"]')).to_be_visible()
            await expect(fresh_group.get_by_role("button", name="Add components to fresh", exact=True)).to_have_count(1)
            await expect(fresh_group.get_by_role("button", name="Release app fresh", exact=True)).to_have_count(0)
            await expect(page.get_by_role("button", name="Release app fresh", exact=True)).to_have_count(0)

    async def test_density_and_focus_on_the_apps_screen(self):
        server_members(self.responses)
        async with self.console_page() as page:
            await self.load(page)
            rows = page.locator("#registry-rows")
            list_button = page.get_by_role("button", name="List", exact=True)
            cards = page.get_by_role("button", name="Cards", exact=True)
            await list_button.click()
            await page.get_by_role("link", name="Apps and local ports", exact=True).click()
            await expect(project(page, "orchard")).to_be_visible()
            await expect(rows).to_have_class("list-view")
            await expect(list_button).to_have_attribute("aria-pressed", "true")

            await page.evaluate(COUNT_LISTENERS)
            entries = await page.evaluate(MARK_NODES)
            self.assertGreaterEqual(entries, 20)
            self.assertEqual(await page.evaluate("() => window.viewNodes.listeners.length"), 2)
            requests = []
            page.on("request", lambda request: requests.append(request.url))
            edit = project(page, "orchard").get_by_role("button", name="Edit orchard component worker on port 41011", exact=True)
            await edit.focus()
            await cards.click()
            await expect(rows).not_to_have_class("list-view")
            self.assertEqual(await page.evaluate("key => localStorage.getItem(key)", DENSITY_KEY), "cards")
            self.assertEqual(await page.evaluate(SAME_NODES), {"entries": True, "controls": True, "listeners": True})
            self.assertEqual(await page.evaluate("() => window.listenersAdded"), 0)
            self.assertEqual(requests, [])

            await edit.focus()
            await page.evaluate("() => { window.focusedBeforePoll = document.activeElement; }")
            await self.poll(page)
            await expect(edit).to_be_focused()
            self.assertFalse(await page.evaluate("() => window.focusedBeforePoll.isConnected"))
            await page.keyboard.press("Enter")
            dialog = page.get_by_role("dialog")
            await expect(dialog).to_have_accessible_name("Edit worker on port 41011")
            await page.keyboard.press("Escape")
            await expect(edit).to_be_focused()

            # A removed project returns focus to the Projects heading.
            release = project(page, "orchard").get_by_role("button", name="Release app orchard", exact=True)
            await release.focus()
            ports = self.responses[PORTS]
            ports["apps"] = [row for row in ports["apps"] if row["project"] != "orchard"]
            await self.poll(page)
            await expect(project(page, "orchard")).to_have_count(0)
            await expect(page.locator("#projects-heading")).to_be_focused()


class LiveViewTests(ConsoleTestCase):
    async def test_list_view_release_keeps_the_live_request_path(self):
        status, port = self.http(f"{PORTS}/{CLAIM_PORT}")
        self.assertEqual(status, 200)
        seeded, = port["permanent"]
        async with self.console_page() as page:
            writes = mutations_from(page)
            await self.load_console(page)
            await page.get_by_role("button", name="List", exact=True).click()
            await expect(page.locator("#registry-rows")).to_have_class("list-view")
            dialog = await self.open_release(page)
            await expect(dialog.locator("#dialog-scope > p")).to_contain_text(
                "Anything listening on this port keeps running. Troll never stops or signals it.")
            async with page.expect_response(lambda reply: reply.request.method == "DELETE") as sent:
                await dialog.get_by_role("button", name="Confirm removal").click()
            reply = await sent.value
            self.assertEqual(urlsplit(reply.url).path, CLAIM_PATH)
            self.assertEqual(await reply.request.header_value("if-match"), seeded["tag"])
            await expect(page.locator("#action-result")).to_contain_text("Claim released.")
            self.assertEqual(writes, [("DELETE", CLAIM_PATH)])
            self.assertEqual(self.registered_services(), [])
            await expect(page.locator("#registry-rows")).to_have_class("list-view")
            await expect(page.locator("#single-claims .panel.empty")).to_have_text(
                "No single claims. Claim a port to register it.")


    async def test_history_deep_link_restores_a_released_claim(self):
        history_path = "/dashboard/api/v1/history"
        async with self.console_page() as page:
            writes = mutations_from(page)
            await self.load_console(page)
            dialog = await self.open_release(page)
            await dialog.get_by_role("button", name="Confirm removal").click()
            await expect(dialog).to_be_hidden()
            self.assertEqual(self.registered_services(), [])

            await page.get_by_role("link", name="History (30d)", exact=True).click()
            await expect(page.locator("#screen-title")).to_have_text("Removal history")
            await expect(page).to_have_title("History · Troll console")
            await expect(page.locator("#history-screen")).to_be_visible()
            await expect(page.locator("#console-screen")).to_be_hidden()
            status, history = self.http(history_path)
            self.assertEqual(status, 200)
            removed, = (item for item in history["entries"] if item["project"] == CLAIM_PROJECT)
            row = page.locator(f"#history-row-{removed['id']}")
            await expect(row).to_contain_text(str(CLAIM_PORT))
            await expect(row).to_contain_text("30d left to restore")

            # A reload proves history works as a direct screen address.
            await page.reload()
            await expect(row).to_be_visible()
            await row.get_by_role("button", name=f"Restore {CLAIM_PROJECT} ({removed['id']})", exact=True).click()
            await expect(dialog).to_have_accessible_name(f"Restore {CLAIM_PROJECT}")
            await expect(dialog.locator("#dialog-scope")).to_contain_text(str(CLAIM_PORT))
            async with page.expect_response(lambda response:
                    response.request.method == "POST" and response.url.endswith("/restore")) as sent:
                await dialog.get_by_role("button", name="Restore", exact=True).click()
            self.assertEqual((await sent.value).status, 200)
            await expect(page.locator("#action-result")).to_contain_text(f"Restored {CLAIM_PROJECT} (1 port).")
            await expect(row).to_have_count(0)
            self.assertEqual(len(self.registered_services()), 1)
            self.assertEqual(writes, [("DELETE", CLAIM_PATH), ("POST", f"{history_path}/{removed['id']}/restore")])
            await page.get_by_role("link", name="Console", exact=True).click()
            await expect(page.get_by_role("button", name=f"Release {CLAIM_PROJECT} on port {CLAIM_PORT}")).to_be_visible()



class LiveAppsTests(ConsoleTestCase):
    def setUp(self):
        super().setUp()
        self.troll.seed_release_targets()
        self.troll.cli("lease", "--project", RELEASE_APP, "--purpose", "Browser app lease",
                       "--for", "1h", "--bind", LOOPBACK)

    def registry(self):
        status, ports = self.http(PORTS)
        self.assertEqual(status, 200)
        return ports

    async def test_release_app_removes_only_the_permanent_members(self):
        status, app = self.http(f"{APPS}/{RELEASE_APP}")
        self.assertEqual(status, 200)
        members = app["entries"]
        self.assertEqual(len(members), 2)
        lease, = (row for row in self.registry()["leases"] if row["project"] == RELEASE_APP)
        async with self.console_page() as page:
            writes = mutations_from(page)
            reply = await page.goto(self.troll.origin + APPS_SCREEN)
            self.assertEqual(reply.status, 200)
            await expect(page.locator("#claim-port")).to_be_enabled()
            await page.get_by_role("button", name="Pause refresh").click()
            group = project(page, RELEASE_APP)
            await expect(group.get_by_role("group", name="Claims", exact=True).locator(".entry")).to_have_count(2)
            await expect(group.get_by_role("group", name="Leases", exact=True).locator(".entry")).to_have_count(1)

            await group.get_by_role("button", name=f"Release app {RELEASE_APP}", exact=True).click()
            dialog = page.get_by_role("dialog")
            await expect_release_description(
                dialog, f"Remove 2 claims for {RELEASE_APP} from the registry. {LISTED_PORTS_EFFECT}")
            listed = dialog.locator("#dialog-scope > ul > li")
            await expect(listed).to_have_count(2)
            for row in members:
                await expect(listed.filter(has_text=f"Port {row['port']} (")).to_have_count(1)
            await expect(listed.filter(has_text=f"Port {lease['port']} (")).to_have_count(0)
            confirm = dialog.get_by_role("button", name="Release app", exact=True)
            await expect(confirm).to_be_disabled()
            await dialog.get_by_label(f"Type {RELEASE_APP} to confirm", exact=True).fill(RELEASE_APP)
            async with page.expect_response(lambda reply: reply.request.method == "DELETE") as sent:
                await confirm.click()
            reply = await sent.value
            self.assertEqual(reply.status, 200)
            self.assertEqual(urlsplit(reply.url).path, f"{APPS}/{RELEASE_APP}")
            self.assertEqual(parse_qs(urlsplit(reply.url).query), {"confirm": [RELEASE_APP]})
            self.assertEqual(await reply.request.header_value("if-match"), app["tag"])
            self.assertEqual(writes, [("DELETE", f"{APPS}/{RELEASE_APP}")])
            await expect(page.locator("#action-result")).to_contain_text(f"Released app {RELEASE_APP}.")

            registry = self.registry()
            self.assertEqual([row for row in registry["apps"] + registry["services"]
                              if row["project"] == RELEASE_APP], [])
            self.assertEqual([(row["port"], row["leased_at"]) for row in registry["leases"]
                              if row["project"] == RELEASE_APP], [(lease["port"], lease["leased_at"])])
            # What remains is a project with only a lease: no app-wide action.
            await expect(group.locator(".entry")).to_have_count(1)
            await expect(group.get_by_role("group", name="Claims", exact=True)).to_have_count(0)
            await expect(group.get_by_role("button", name=re.compile(r"^(Release app|Add components)"))).to_have_count(0)
            await expect(page.locator("#screen-title")).to_have_text("Apps and local ports")


# ---------------------------------------------------------------------------
# Search, summaries and presentation (task 9.4)
# ---------------------------------------------------------------------------

# The entries a screen shows, and those that match every filter. A row outside
# a group is shown only because it matches. A row in a group is marked when it
# matches and is context otherwise, as is a red zone shown for its conflicts.
READ_ROWS = """() => {
    const entries = [...document.querySelectorAll('#registry-rows .entry')];
    const ids = nodes => nodes.map(node => node.id).sort();
    return {
        shown: ids(entries),
        matched: ids(entries.filter(node => !node.classList.contains('zone-entry') &&
            (node.classList.contains('match') || !node.closest('.group')))),
        summary: document.getElementById('match-summary').textContent,
    };
}"""


COLOUR = "node => getComputedStyle(node).color"
SEARCH_LABEL = "Search"


def lease_id(row):
    return f"lease-port-{row['port']}-{row['bind'].replace(':', '_').replace('.', '-')}-{row['leased_at']}"


def with_drift(responses):
    """Fill the drift lists with rows the page can join: silent claims and expiring leases."""
    ports, drift = responses[PORTS], responses[DRIFT]
    silent = [dict(row, tier="permanent") for row in ports["apps"] + ports["services"]
              if row.get("status") == "silent"]
    expiring = [row for row in ports["leases"] if row["port"] in (42010, 42011, 42012)]
    drift["claimed_silent"] = silent
    drift["leases_expiring"] = expiring
    drift["counts"].update(claimed_silent=len(silent), leases_expiring=len(expiring))
    return responses


def search_box(page):
    return page.get_by_label(SEARCH_LABEL, exact=True)


async def read_rows(page):
    return await page.evaluate(READ_ROWS)


class SearchTests(SyntheticPage):
    async def test_search_matches_port_service_owner_project_component_and_process(self):
        self.responses[PORTS]["unregistered"][0]["owners"][0]["cwd"] = "/hidden-search-path"
        # A component name that no other field of any row holds.
        self.responses[PORTS]["apps"].append(claim(41014, "kiln", "Kiln scheduler", component="cron"))
        server_members(self.responses)
        stack_row = next(row for row in self.responses[PORTS]["leases"] if row["port"] == 42030)
        atlas_leases = [lease_id(row) for row in self.responses[PORTS]["leases"] if row["project"] == "atlas"]
        frontend = next(row for row in self.responses[PORTS]["leases"] if row.get("component") == "frontend")
        async with self.console_page() as page:
            requests = []
            await self.load(page)
            page.on("request", lambda request: requests.append(request.url))
            search = search_box(page)
            await expect(search).to_have_attribute("type", "search")
            for label, query, expected in (
                ("port", "41011", ["permanent-port-41011-127-0-0-1"]),
                ("service", "Orchard worker", ["permanent-port-41011-127-0-0-1"]),
                ("service, any case", "ARCHIVE REPLICATION", ["permanent-port-41021-0-0-0-0"]),
                ("claim owner and project", "beacon fixture-user", ["permanent-port-41020-127-0-0-1"]),
                ("component", "worker", ["permanent-port-41011-127-0-0-1"]),
                # Queries that only the project field, or only the component field, can satisfy,
                # except "atlas": the stack lease also holds it in its purpose and its group.
                ("claim project only", "lan-only", ["permanent-port-41022-192-0-2-10"]),
                ("lease project, and the stack's purpose and group", "atlas", atlas_leases),
                ("claim component only", "cron", ["permanent-port-41014-127-0-0-1"]),
                ("lease component only", "frontend", [lease_id(frontend)]),
                ("process name", "orchard-web", ["permanent-port-41010-127-0-0-1"]),
                ("process name of an unregistered socket", "node", ["unregistered-socket-501"]),
                ("lease purpose", "soak", [lease_id(stack_row)]),
                ("stack group", "atlas-soak", [lease_id(stack_row)]),
                ("nothing", "no-such-text", []),
                # Terms are ANDed, and each must be inside one field.
                ("terms across fields", "orchard missing", []),
                ("a term cannot span two fields", "orchardweb", []),
                ("the bind is not searched", "::1", []),
                ("protocol has a dedicated filter", "tcp", []),
                ("Info-only path is not searched", "hidden-search-path", []),
            ):
                with self.subTest(search=label):
                    await search.fill(query)
                    rows = await read_rows(page)
                    self.assertEqual(rows["matched"], sorted(expected), query)
            # A holder matches every lease and none of the claims.
            await search.fill("fixture-lane")
            rows = await read_rows(page)
            self.assertTrue(rows["matched"])
            self.assertTrue(all(node.startswith("lease-port-") for node in rows["matched"]))
            self.assertEqual(len(rows["matched"]), len(self.responses[PORTS]["leases"]))
            # Search reads the snapshot: it makes no request.
            self.assertEqual(requests, [])

            # The same search on the Apps screen keeps a project in view.
            await search.fill("orchard-web")
            await page.get_by_role("link", name="Apps and local ports", exact=True).click()
            orchard = project(page, "orchard")
            await expect(orchard.locator(".entry")).to_have_count(3)
            await expect(orchard.locator(".entry.match")).to_have_count(1)
            await expect(entry(page, "permanent-port-41010-127-0-0-1")).to_have_class(re.compile(r"^entry(?: entry-[a-z-]+)? match$"))
            await expect(page.locator("#project-rows section.project")).to_have_count(1)
            await expect(search).to_have_value("orchard-web")

    async def test_matched_count_is_distinct_from_context_rows(self):
        async with self.console_page() as page:
            await self.load(page)
            summary = page.locator("#match-summary")
            await expect(summary).to_have_text("")
            await search_box(page).fill("orchard-web")
            # One claim matches; its two siblings are shown as the group's context.
            await expect(summary).to_have_text("1 matched · 2 context rows shown")
            group = page.locator("#app-groups").get_by_role("article", name="orchard", exact=True)
            await expect(group.locator(".entry")).to_have_count(3)
            await expect(group.locator(".entry.match")).to_have_count(1)
            await expect(group.locator(".match-note")).to_have_text("Matches filter")
            await expect(summary).to_have_attribute("role", "status")

            await search_box(page).fill("41011")
            await expect(summary).to_have_text("1 matched · 2 context rows shown")
            # A row outside any group is matched on its own: no context.
            await search_box(page).fill("43010")
            await expect(summary).to_have_text("1 matched")
            # The filtered-empty state names itself and counts nothing.
            await search_box(page).fill("no-such-text")
            await expect(summary).to_have_text("0 matched")
            await expect(page.locator("#app-groups .panel.empty")).to_have_text("No matching entries.")
            await expect(page.locator("#lease-rows .panel.empty")).to_have_text("No matching entries.")
            await search_box(page).fill("   ")
            await expect(summary).to_have_text("")
            await expect(page.locator("#registry-rows .panel.empty")).to_have_count(0)

    async def test_search_composes_with_drift_kind_and_listener_in_either_order(self):
        # System listeners: one under a lease and one that nobody has claimed.
        ports = self.responses[PORTS]
        hour = next(row for row in ports["leases"] if row["port"] == 42012)
        hour.update(status="listening", listeners=[socket(42012, "s42012", kind="system")])
        ports["unregistered"].append(socket(43012, "503", kind="system"))
        self.responses[DRIFT]["counts"]["listening_unclaimed"] = len(self.responses[DRIFT]["listening_unclaimed"])
        with_drift(self.responses)
        values = {
            "search": ["beacon", "fixture-lane"],
            "drift": ["listening_unclaimed", "claimed_silent", "leases_expiring", "zone_conflicts"],
            "kind": ["ours", "system", "third-party", "unknown"],
            "listener": ["listening", "silent", "unknown"],
        }
        async with self.console_page() as page:
            await self.load(page)
            unfiltered = await read_rows(page)
            self.assertEqual(unfiltered["summary"], "")

            def summary_count(rows):
                """The number the match summary states, as in "4 matched · 2 context rows shown"."""
                found = re.fullmatch(r"(\d+) matched(?: · \d+ context rows? shown)?", rows["summary"])
                self.assertIsNotNone(found, rows["summary"])
                return int(found.group(1))

            async def apply(control, value):
                if control == "search":
                    await search_box(page).fill(value)
                elif control == "drift":
                    await page.locator(f'[data-drift="{value}"]').click()
                elif control == "kind":
                    await page.get_by_label("Process kind", exact=True).select_option(value)
                else:
                    await page.get_by_label("Listener", exact=True).select_option(value)

            async def reset():
                await search_box(page).fill("")
                await page.get_by_label("Process kind", exact=True).select_option("all")
                await page.get_by_label("Listener", exact=True).select_option("all")
                for button in await page.locator('[data-drift][aria-pressed="true"]').all():
                    await button.click()
                await expect(page.locator('[data-drift][aria-pressed="true"]')).to_have_count(0)

            singles = {}
            for control, choices in values.items():
                for value in choices:
                    await reset()
                    await apply(control, value)
                    singles[control, value] = await read_rows(page)
                    self.assertTrue(singles[control, value]["matched"], (control, value))
                    self.assertEqual(summary_count(singles[control, value]),
                                     len(singles[control, value]["matched"]), (control, value))
            # The system kind keeps exactly the two system listeners' rows.
            self.assertEqual(singles["kind", "system"]["matched"], sorted([lease_id(hour), "unregistered-socket-503"]))
            await reset()
            self.assertEqual(await read_rows(page), unfiltered)

            controls = list(values)
            pairs = nonempty = narrowed = 0
            for first_index, first in enumerate(controls):
                for second in controls[first_index + 1:]:
                    for first_value in values[first]:
                        for second_value in values[second]:
                            results = []
                            for order in ((first, first_value, second, second_value),
                                          (second, second_value, first, first_value)):
                                await reset()
                                await apply(*order[:2])
                                await apply(*order[2:])
                                results.append(await read_rows(page))
                            label = (first, first_value, second, second_value)
                            pairs += 1
                            # Either order reaches the same rows, marks and counts ...
                            self.assertEqual(results[0], results[1], label)
                            # ... and they are exactly the rows that match both filters alone.
                            one, two = singles[first, first_value], singles[second, second_value]
                            both = sorted(set(one["matched"]) & set(two["matched"]))
                            self.assertEqual(results[0]["matched"], both, label)
                            # ... and the summary counts that intersection.
                            self.assertEqual(summary_count(results[0]), len(both), label)
                            nonempty += bool(both)
                            narrowed += bool(both) and len(both) < min(len(one["matched"]), len(two["matched"]))
            self.assertEqual(pairs, 62)
            # The comparison is not vacuous: many pairs keep rows and many narrow them.
            self.assertGreaterEqual(nonempty, 20)
            self.assertGreaterEqual(narrowed, 4)

    async def test_any_listener_state_clears_only_the_listener_state(self):
        with_drift(self.responses)
        async with self.console_page() as page:
            await self.load(page)
            listener = page.get_by_label("Listener", exact=True)
            kind = page.get_by_label("Process kind", exact=True)
            await search_box(page).fill("orchard")
            await page.locator('[data-drift="claimed_silent"]').click()
            await kind.select_option("unknown")
            before = await read_rows(page)
            await listener.select_option("listening")
            self.assertNotEqual(await read_rows(page), before)
            await listener.select_option("all")
            self.assertEqual(await read_rows(page), before)
            await expect(search_box(page)).to_have_value("orchard")
            await expect(page.locator('[data-drift="claimed_silent"]')).to_have_attribute("aria-pressed", "true")
            await expect(kind).to_have_value("unknown")
            await expect(listener.locator("option").first).to_have_text("Any listener state")

    async def test_jump_to_a_hidden_entry_clears_search_and_a_missed_jump_keeps_it(self):
        async with self.console_page() as page:
            await self.load(page)
            await search_box(page).fill("fixture-lane")
            zone = entry(page, "zone-row-legacy-range")
            await expect(zone).to_have_count(0)
            # A fragment that names nothing leaves the search and the rows alone.
            before = await read_rows(page)
            await page.evaluate("() => { location.hash = 'no-such-entry'; }")
            await expect(page).to_have_url(re.compile(r"#no-such-entry$"))
            self.assertEqual(await read_rows(page), before)
            await expect(search_box(page)).to_have_value("fixture-lane")
            # A target the search hides is revealed, and the search is cleared.
            await page.evaluate("() => { location.hash = 'permanent-port-41020-127-0-0-1'; }")
            await expect(entry(page, "permanent-port-41020-127-0-0-1")).to_be_focused()
            await expect(search_box(page)).to_have_value("")

    async def test_search_keeps_the_loading_scan_stale_and_retry_states(self):
        with_drift(self.responses)
        gate = asyncio.Event()
        failing = False

        async def respond(route):
            path = route.request.url.removeprefix(self.troll.origin)
            if path == SNAPSHOT and not gate.is_set():
                await gate.wait()
            if path == SNAPSHOT and failing:
                await route.fulfill(status=503, json={"error": {"message": "Service unavailable"}})
            elif path == SNAPSHOT:
                await fulfill_snapshot(route, self.responses)
            elif path in self.responses:
                await route.fulfill(json=self.responses[path])
            else:
                await route.continue_()

        async with self.console_page() as page:
            await page.route(f"{self.troll.origin}/dashboard/api/v1/**", respond)
            await page.clock.install(time=START)
            await page.clock.pause_at(NOW)
            await page.goto(self.troll.origin + "/?screen=console")
            # Loading: the page says so, shows no count, and takes the search.
            await expect(page.locator("#loading-status")).to_be_visible()
            await expect(page.locator("#match-summary")).to_have_text("")
            await expect(page.locator(".entry")).to_have_count(0)
            await search_box(page).fill("orchard")
            gate.set()
            await expect(page.locator(".entry").first).to_be_visible()
            await expect(page.locator("#loading-status")).to_be_hidden()
            await expect(search_box(page)).to_have_value("orchard")
            await expect(page.locator("#match-summary")).to_have_text("3 matched")
            orchard_rows = ["permanent-port-41010-127-0-0-1", "permanent-port-41011-127-0-0-1", "permanent-port-41012-__1"]
            self.assertEqual((await read_rows(page))["shown"], orchard_rows)

            # Incomplete scan: the warning stays, and the search still narrows.
            self.responses[DRIFT]["complete"] = False
            self.responses[DRIFT]["skipped_rows"] = 2
            await page.get_by_role("button", name="Refresh now").click()
            await expect(page.locator("#scan-warning")).to_contain_text("Listener scan incomplete")
            await expect(page.locator("#match-summary")).to_have_text("3 matched")

            self.responses[DRIFT]["skipped_rows"] = 0
            self.responses[DRIFT]["incomplete_protocols"] = ["tcp", "udp"]
            await page.get_by_role("button", name="Refresh now").click()
            await expect(page.locator("#scan-warning")).to_contain_text("TCP and UDP")
            await expect(page.locator("#match-summary")).to_have_text("3 matched")

            # Stale: a failed read keeps the searched rows, outlined, with a Retry that recovers.
            failing = True
            await page.get_by_role("button", name="Refresh now").click()
            await expect(page.locator("#fetch-error")).to_be_visible()
            await expect(page.locator("#registry-rows")).to_have_class(re.compile(r"\bstale\b"))
            await expect(page.locator("#match-summary")).to_have_text("3 matched")
            await expect(search_box(page)).to_have_value("orchard")
            failing = False
            await page.get_by_role("button", name="Retry").click()
            await expect(page.locator("#fetch-error")).to_be_hidden()
            await expect(page.locator("#registry-rows")).not_to_have_class(re.compile(r"\bstale\b"))
            await expect(page.locator("#match-summary")).to_have_text("3 matched")

            # Empty: with nothing registered the panels name the empty state, not a filter miss.
            for tier in ("apps", "services", "leases", "unregistered"):
                self.responses[PORTS][tier] = []
            await search_box(page).fill("")
            await page.get_by_role("button", name="Refresh now").click()
            await expect(page.locator("#app-groups .panel.empty")).to_have_text(
                "No apps. Reserve an app to allocate its component ports.")
            await search_box(page).fill("orchard")
            await expect(page.locator("#app-groups .panel.empty")).to_have_text("No matching entries.")
            await expect(page.locator("#match-summary")).to_have_text("0 matched")
            await search_box(page).fill("")
            await page.get_by_role("link", name="Apps and local ports", exact=True).click()
            await expect(page.locator("#project-rows .panel.empty")).to_have_text("No projects.")


class SummaryTests(SyntheticPage):
    def expected_counts(self):
        ports = self.responses[PORTS]
        sockets = {listener["id"] for row in ports["apps"] + ports["services"] + ports["leases"]
                   for listener in row["listeners"]} | {row["id"] for row in ports["unregistered"]}
        return len(ports["apps"]) + len(ports["services"]), len(ports["leases"]), len(sockets)

    async def test_headline_counts_come_from_the_one_ports_read(self):
        ports = self.responses[PORTS]
        # One socket seen on two rows (a wildcard listener) is one listening socket.
        shared = ports["apps"][0]["listeners"][0]
        next(row for row in ports["leases"] if row["port"] == 42012)["listeners"] = [dict(shared)]
        next(row for row in ports["leases"] if row["port"] == 42012)["status"] = "listening"
        claims, leases, sockets = self.expected_counts()
        async with self.console_page() as page:
            await self.load(page)
            tiles = page.locator("#drift-filters")
            await expect(tiles.locator("#claims-held")).to_have_text(str(claims))
            await expect(tiles.locator("#leases-held")).to_have_text(str(leases))
            await expect(tiles.locator("#listening-now")).to_have_text(str(sockets))
            # The tile carries no note counted from /ports beside the /drift count of unclaimed sockets.
            listening = tiles.locator(".stat").filter(has=page.locator("#listening-now"))
            await expect(listening.locator(".stat-note")).to_have_count(0)
            await expect(listening.locator(".metric")).to_have_accessible_name("Listening unclaimed 2")
            self.assertEqual(sockets, 7)
            # The Zone conflicts tile is as tall as the tiles beside it in its row.
            for width in (1280, 600):
                with self.subTest(width=width):
                    await page.set_viewport_size({"width": width, "height": 900})
                    if width == 1280:
                        lines = await page.locator("#expiring-label").evaluate("""label => {
                            const range = document.createRange();
                            range.selectNodeContents(label.lastChild);
                            return range.getClientRects().length;
                        }""")
                        self.assertEqual(lines, 1)
                    boxes = await page.evaluate("""() => [...document.querySelectorAll('#drift-filters > .stat')]
                        .map(tile => { const box = (tile.matches('.stat-drift') ? tile.querySelector('.metric') : tile)
                            .getBoundingClientRect(); return [box.top, box.bottom].map(Math.round); })""")
                    zone = boxes[3]
                    neighbours = [box for box in boxes[:3] if box[0] == zone[0]]
                    self.assertTrue(neighbours, boxes)
                    self.assertEqual({tuple(box) for box in neighbours}, {tuple(zone)}, boxes)
            # The decorative bridge mark and rack are hidden from assistive technology.
            for selector in (".brand-mark", ".rack-frame"):
                await expect(page.locator(selector).first).to_have_attribute("aria-hidden", "true")
            await expect(page.locator(".stat .rack i")).to_have_count(8)
            await expect(page.locator(".brand .brand-mark")).to_have_count(1)

            # A new registry read updates them on the next poll.
            ports["apps"].append(claim(41070, "extra", "Extra claim", status="silent"))
            await self.poll(page)
            await expect(tiles.locator("#claims-held")).to_have_text(str(claims + 1))

    async def test_five_minute_urgency_is_apart_from_the_two_hour_drift_window(self):
        ports = self.responses[PORTS]
        ports["leases"] = [
            lease(42101, "atlas", "Four minutes", leased=-3300, expires=240),
            lease(42102, "atlas", "Ninety minutes", leased=-600, expires=5400),
            lease(42103, "atlas", "Three hours", leased=-600, expires=10800),
        ]
        drift = self.responses[DRIFT]
        drift["leases_expiring"] = ports["leases"][:2]
        drift["counts"]["leases_expiring"] = 2
        async with self.console_page() as page:
            await self.load(page)
            # The drift count holds both leases inside the two-hour window ...
            await expect(page.locator('[data-drift="leases_expiring"] [data-count]')).to_have_text("2")
            await expect(page.locator('[data-drift="leases_expiring"]')).to_have_accessible_name(
                "Leases expiring within 2 h 2")
            # ... and the urgency marker holds only the first.
            await expect(page.locator("#leases-urgent")).to_have_text("1 lease expires within five minutes")
            await expect(page.locator("#leases-urgent")).to_have_class("stat-note urgent")
            by_purpose = {row["purpose"]: row for row in ports["leases"]}

            def node(purpose):
                return entry(page, lease_id(by_purpose[purpose]))

            await expect(node("Four minutes").locator(".expiry .state")).to_have_text("Expires within 5 minutes")
            await expect(node("Four minutes").get_by_role("meter")).to_have_class("lease-meter warm")
            await expect(node("Ninety minutes").locator(".expiry .state")).to_have_text("Expiring soon")
            await expect(node("Ninety minutes").get_by_role("meter")).to_have_class("lease-meter")
            await expect(node("Three hours").locator(".expiry .state")).to_have_count(0)
            await self.advance(page, 300)
            await expect(page.locator("#leases-urgent")).to_have_text("No lease expires within five minutes")
            await expect(page.locator("#leases-urgent")).to_have_class("stat-note")
            await expect(node("Ninety minutes").locator(".expiry .state")).to_have_text("Expiring soon")

    async def test_zero_counts_are_neutral_and_positive_counts_warn(self):
        calm(self.responses)
        async with self.console_page() as page:
            await self.load(page)
            count = lambda key: page.locator(f'[data-drift="{key}"] [data-count]')
            text = await page.evaluate("() => getComputedStyle(document.body).color")
            muted = await page.locator(".stat-label").first.evaluate(COLOUR)
            self.assertNotEqual(text, muted)
            # Zero: the expiry and conflict counts are in the page's ordinary ink.
            await expect(count("leases_expiring")).to_have_text("0")
            await expect(count("leases_expiring")).not_to_have_class(re.compile(r"expire-ink"))
            self.assertEqual(await count("leases_expiring").evaluate(COLOUR), text)
            await expect(page.locator("#leases-urgent")).to_have_text("No lease expires within five minutes")
            self.assertEqual(await page.locator("#leases-urgent").evaluate(COLOUR), muted)
            await expect(count("claimed_silent")).to_have_text("0")
            self.assertEqual(await count("claimed_silent").evaluate(COLOUR), text)

            self.responses[DRIFT]["leases_expiring"] = [self.responses[PORTS]["leases"][0]]
            self.responses[DRIFT]["counts"]["leases_expiring"] = 1
            await self.poll(page)
            await expect(count("leases_expiring")).to_have_text("1")
            await expect(count("leases_expiring")).to_have_class(re.compile(r"expire-ink"))
            self.assertNotEqual(await count("leases_expiring").evaluate(COLOUR), text)
            await expect(count("zone_conflicts")).to_have_class(re.compile(r"conflict-ink"))
            self.assertNotEqual(await count("zone_conflicts").evaluate(COLOUR), text)
            # Back to zero: neutral again.
            self.responses[DRIFT]["leases_expiring"] = []
            self.responses[DRIFT]["counts"]["leases_expiring"] = 0
            await self.poll(page)
            self.assertEqual(await count("leases_expiring").evaluate(COLOUR), text)


class LiveSummaryTests(ConsoleTestCase):
    def setUp(self):
        super().setUp()
        # A socket nobody has claimed, and leases on both sides of the two-hour window.
        self.unclaimed = net.socket()
        self.addCleanup(self.unclaimed.close)
        self.unclaimed.bind((LOOPBACK, 0))
        self.unclaimed.listen()
        self.leases = {}
        for project_name, purpose, span in (
            ("drift-soon", "Four minutes", "4m"), ("drift-later", "Ninety minutes", "90m"),
            ("drift-far", "Three hours", "3h"),
        ):
            self.troll.cli("lease", "--project", project_name, "--purpose", purpose, "--for", span,
                           "--bind", LOOPBACK)
            self.leases[purpose] = project_name
        # A red zone over the seeded claim: one zone conflict.
        self.troll.cli("zone", "add", "drift-zone", "--ports", str(CLAIM_PORT), "--reason", "Browser drift check")

    def cli_counts(self):
        result = subprocess.run(
            self.troll.command("list", "--drift", "--json"), cwd=self.troll.directory, env=self.troll.env,
            stdin=subprocess.DEVNULL, capture_output=True, timeout=WAIT_SECONDS, check=True)
        return json.loads(result.stdout)["counts"]

    async def test_all_four_drift_counts_equal_the_command_line_json(self):
        keys = ("listening_unclaimed", "claimed_silent", "leases_expiring", "zone_conflicts")
        async with self.console_page() as page:
            for attempt in range(5):
                before = self.cli_counts()
                await self.load_console(page) if attempt == 0 else await page.reload()
                await expect(page.locator(".entry").first).to_be_visible()
                page_counts = {}
                for key in keys:
                    text = await page.locator(f'[data-drift="{key}"] [data-count]').inner_text()
                    page_counts[key] = int(text)
                after = self.cli_counts()
                # The host's own sockets can change between the reads: compare only a steady CLI reading.
                if before == after:
                    break
            else:
                self.fail(f"the host's listening sockets kept changing: {before} then {after}")
            self.assertEqual(page_counts, {key: before[key] for key in keys})
            # Every count is non-zero, so equality is not two zeros: the sockets, the silent
            # claim, the two leases inside two hours (not the third) and the zone conflict.
            self.assertGreaterEqual(before["listening_unclaimed"], 1)
            self.assertGreaterEqual(before["claimed_silent"], 1)
            self.assertEqual(before["leases_expiring"], 2)
            self.assertGreaterEqual(before["zone_conflicts"], 1)

            # The drift window and the urgency marker are measured apart.
            await expect(page.locator("#leases-urgent")).to_have_text("1 lease expires within five minutes")

            def lease_node(purpose):
                return page.locator("#lease-rows .entry").filter(has_text=purpose)

            await expect(lease_node("Four minutes").locator(".expiry .state")).to_have_text("Expires within 5 minutes")
            await expect(lease_node("Four minutes").get_by_role("meter")).to_have_class("lease-meter warm")
            await expect(lease_node("Ninety minutes").locator(".expiry .state")).to_have_text("Expiring soon")
            await expect(lease_node("Ninety minutes").get_by_role("meter")).to_have_class("lease-meter")
            await expect(lease_node("Three hours").locator(".expiry .state")).to_have_count(0)
            await expect(page.locator("#leases-held")).to_have_text("3")
            await expect(page.locator("#claims-held")).to_have_text("1")


# The pointer's last pixel inside a node's hit area: walk up from below its box.
LAST_HIT_PIXEL = """node => {
    const box = node.getBoundingClientRect();
    const x = box.left + box.width / 2;
    for (let y = Math.ceil(box.bottom) + 4; y > box.top; y -= 1) {
        const hit = document.elementFromPoint(x, y);
        if (hit && node.contains(hit)) return {x, y};
    }
    return null;
}"""

RECT = """node => {
    const box = node.getBoundingClientRect();
    return [box.left, box.top, box.width, box.height].map(value => Math.round(value * 100) / 100);
}"""

# Every transform, transition and animation the page applies, element by element.
MOTION = """() => {
    const moving = [...document.querySelectorAll('body *')].flatMap(node => {
        const style = getComputedStyle(node);
        const found = [];
        // The skip link waits off screen until it is focused: a position, not a movement.
        if (node.matches('.skip')) return found;
        if (style.transform !== 'none') found.push('transform');
        if (style.perspective !== 'none') found.push('perspective');
        if (style.transitionDuration.split(',').some(value => parseFloat(value) > 0)) found.push('transition');
        if (style.animationName !== 'none') found.push('animation');
        return found.map(kind => `${node.localName}.${node.className} ${kind}`);
    });
    return {moving, running: document.getAnimations().length};
}"""

# Colour of a node against what it is drawn on, as rgb: the nearest opaque background.
CONTRAST = """node => {
    const parse = text => (text.match(/[\\d.]+/g) || []).map(Number);
    const light = ([r, g, b]) => [r, g, b].map(value => {
        const channel = value / 255;
        return channel <= 0.03928 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
    }).reduce((sum, channel, index) => sum + channel * [0.2126, 0.7152, 0.0722][index], 0);
    const ratio = (a, b) => {
        const [high, low] = [light(a), light(b)].sort((x, y) => y - x);
        return (high + 0.05) / (low + 0.05);
    };
    const ground = start => {
        for (let at = start; at; at = at.parentElement) {
            const value = parse(getComputedStyle(at).backgroundColor);
            if (value.length === 3 || (value.length === 4 && value[3] === 1)) return value.slice(0, 3);
        }
        return [255, 255, 255];
    };
    const style = getComputedStyle(node);
    const own = parse(style.backgroundColor);
    const background = own.length === 3 || (own.length === 4 && own[3] === 1) ? own.slice(0, 3) : ground(node);
    return {
        text: ratio(parse(style.color).slice(0, 3), background),
        border: parseFloat(style.borderTopWidth) > 0 ? ratio(parse(style.borderTopColor).slice(0, 3), ground(node.parentElement)) : null,
    };
}"""

# Walk the Tab order and describe each stop's focus indicator.
FOCUS_STOP = """() => {
    const node = document.activeElement;
    const style = getComputedStyle(node);
    const visited = window.visited ??= new WeakSet();
    const repeat = visited.has(node);
    visited.add(node);
    return {
        repeat, tag: node.localName, id: node.id, drift: node.dataset.drift ?? null,
        name: node.getAttribute('aria-label') || node.textContent.trim().slice(0, 40),
        visible: node.matches(':focus-visible'), outline: style.outlineStyle,
        width: parseFloat(style.outlineWidth), shown: node.getBoundingClientRect().width > 0,
    };
}"""

SHARED = 41060
COMPONENT_APP = "shared-app"
COMPONENT_BINDS = {"web": "192.0.2.20", "api": "2001:db8::20"}


def share_a_port(responses):
    """Put a claim, a lease and a listener on each of two binds of one port, and two components of one app."""
    ports = responses[PORTS]
    ports["apps"] += [
        claim(SHARED, "shared-one", "Shared service one", bind=LOOPBACK),
        claim(SHARED, "shared-two", "Shared service two", bind="::1", status="silent"),
        # Two component claims of one app on two more binds of the same port.
        claim(SHARED, COMPONENT_APP, "Shared app web", bind=COMPONENT_BINDS["web"], component="web",
              tag="claim-web"),
        claim(SHARED, COMPONENT_APP, "Shared app api", bind=COMPONENT_BINDS["api"], component="api",
              tag="claim-api"),
    ]
    # Two leases of one project and one purpose: without the bind their names would be the same.
    ports["leases"] += [lease(SHARED, "shared-three", "Shared lease", leased=-600, expires=3000, bind="192.0.2.10"),
                        lease(SHARED, "shared-three", "Shared lease", leased=-600, expires=3000, bind="::1")]
    ports["unregistered"] += [socket(SHARED, "504", bind="0.0.0.0", kind="third-party", owners=[(900, "proxy")])]
    return responses


WRITE_NAMES = """() => [...document.querySelectorAll('[data-write]')]
    .map(node => node.getAttribute('aria-label') || node.textContent.trim())"""


class PresentationTests(SyntheticPage):
    async def test_a_card_does_not_move_under_the_pointer_on_hover(self):
        async with self.console_page() as page:
            await self.load(page)
            card = entry(page, "permanent-port-41020-127-0-0-1")
            await card.scroll_into_view_if_needed()
            await page.mouse.move(0, 0)
            rest = await card.evaluate(RECT)
            controls = await card.locator("button, a").evaluate_all(
                "nodes => nodes.map(node => { const box = node.getBoundingClientRect(); return [box.left, box.top]; })")
            shadow = await card.evaluate("node => getComputedStyle(node).boxShadow")
            self.assertTrue(controls)
            point = await card.evaluate(LAST_HIT_PIXEL)
            self.assertIsNotNone(point)
            await page.mouse.move(point["x"], point["y"])
            self.assertTrue(await card.evaluate("node => node.matches(':hover')"))
            # The lift is drawn: the shadow changes once the transition has run ...
            await expect(card).not_to_have_css("box-shadow", shadow)
            # ... and neither the card nor a control in it has moved, so the pointer keeps the hover.
            self.assertEqual(await card.evaluate(RECT), rest)
            self.assertEqual(await card.locator("button, a").evaluate_all(
                "nodes => nodes.map(node => { const box = node.getBoundingClientRect(); return [box.left, box.top]; })"),
                controls)
            self.assertEqual(await card.evaluate(LAST_HIT_PIXEL), point)
            self.assertTrue(await card.evaluate("node => node.matches(':hover')"))
            # Leaving puts the shadow back.
            await page.mouse.move(0, 0)
            await expect(card).to_have_css("box-shadow", shadow)

    async def test_reduced_motion_is_flat_and_stationary(self):
        async with self.console_page() as page:
            await self.load(page)
            normal = await page.evaluate(MOTION)
            # The default look has depth: transforms, perspective and a transition.
            for kind in ("transform", "perspective", "transition"):
                self.assertTrue(any(line.endswith(kind) for line in normal["moving"]), kind)
            await page.emulate_media(reduced_motion="reduce")
            reduced = await page.evaluate(MOTION)
            self.assertEqual(reduced["moving"], [])
            self.assertEqual(reduced["running"], 0)
            # The bridge mark and rack stay visible without motion.
            await expect(page.locator(".brand .brand-mark")).to_be_visible()
            await expect(page.locator(".stat .rack i").first).to_be_visible()
            # A card keeps its place with the hover too.
            card = entry(page, "permanent-port-41020-127-0-0-1")
            await card.scroll_into_view_if_needed()
            rest = await card.evaluate(RECT)
            point = await card.evaluate(LAST_HIT_PIXEL)
            await page.mouse.move(point["x"], point["y"])
            self.assertEqual(await card.evaluate(RECT), rest)
            await page.emulate_media(reduced_motion="no-preference")
            self.assertEqual(await page.evaluate(MOTION), normal)

    async def test_forced_colours_keep_controls_legible(self):
        async with self.console_page() as page:
            await page.emulate_media(forced_colors="active")
            await self.load(page)
            self.assertTrue(await page.evaluate("() => matchMedia('(forced-colors: active)').matches"))
            controls = page.locator(
                "button, select, input, a.button, .brand .brand-mark, .stat .rack i")
            self.assertGreater(await controls.count(), 60)
            for index in range(await controls.count()):
                node = controls.nth(index)
                if not await node.is_visible():
                    continue
                label = await node.evaluate("node => node.localName + '.' + node.className")
                measured = await node.evaluate(CONTRAST)
                if label.startswith(("button", "select", "input", "a.button")):
                    self.assertGreaterEqual(measured["text"], 4.5, label)
                    self.assertIsNotNone(measured["border"], label)
                    self.assertGreaterEqual(measured["border"], 3, label)
                elif label.startswith("i."):
                    # The cube and the rack keep an outline, so they do not vanish into the ground.
                    width = await node.evaluate("node => parseFloat(getComputedStyle(node).borderTopWidth)")
                    self.assertGreaterEqual(width, 1, label)
                    self.assertGreaterEqual(measured["border"], 3, label)
            # A pressed filter differs from an unpressed one by more than a fill.
            filter_button = page.locator('[data-drift="claimed_silent"]')
            idle = await filter_button.evaluate(
                "node => [getComputedStyle(node).borderTopColor, getComputedStyle(node).textDecorationLine]")
            await filter_button.click()
            await expect(filter_button).to_have_attribute("aria-pressed", "true")
            pressed = await filter_button.evaluate(
                "node => [getComputedStyle(node).borderTopColor, getComputedStyle(node).textDecorationLine]")
            self.assertNotEqual(pressed, idle)
            # Focus stays visible.
            await search_box(page).focus()
            await page.keyboard.press("Shift+Tab")
            await page.keyboard.press("Tab")
            stop = await page.evaluate(FOCUS_STOP)
            self.assertEqual((stop["id"], stop["visible"], stop["outline"]), ("search-filter", True, "solid"))
            self.assertGreaterEqual(stop["width"], 2)

    async def test_every_tab_stop_shows_focus(self):
        async with self.console_page() as page:
            await self.load(page)
            for label, screen, layout in (("Console cards", None, "Cards"), ("Console list", None, "List"),
                                          ("Apps list", "Apps and local ports", "List")):
                with self.subTest(label):
                    if screen:
                        await page.get_by_role("link", name=screen, exact=True).click()
                        await expect(page.locator("#project-rows")).to_be_visible()
                    await page.get_by_role("button", name=layout, exact=True).click()
                    # Start at the skip link, the first stop, and go round once.
                    await page.evaluate("() => { window.visited = new WeakSet(); document.querySelector('#advanced .skip').focus(); }")
                    # Keys, not the click that chose the layout, decide that focus shows.
                    await page.keyboard.press("Tab")
                    await page.keyboard.press("Shift+Tab")
                    stops = []
                    for _ in range(900):
                        stop = await page.evaluate(FOCUS_STOP)
                        if stop["repeat"] or stop["tag"] == "body":
                            break
                        stops.append(stop)
                        await page.keyboard.press("Tab")
                    self.assertGreater(len(stops), 40)
                    self.assertEqual([stop for stop in stops if not stop["visible"]], [])
                    self.assertEqual([stop for stop in stops if stop["outline"] != "solid" or stop["width"] < 2], [])
                    self.assertIn("search-filter", [stop["id"] for stop in stops])
                    # The walk reached the Claimed silent filter as a Tab stop.
                    self.assertIn("claimed_silent", [stop["drift"] for stop in stops])

    async def test_list_rows_are_compact_and_aligned(self):
        async with self.console_page() as page:
            await self.load(page, density="list")
            await page.set_viewport_size({"width": 1280, "height": 900})
            sections = await page.evaluate("""() => [...document.querySelectorAll('.entries')].map(list => {
                const rows = [...list.querySelectorAll(':scope > .entry')];
                return rows.map(row => {
                    const origin = row.getBoundingClientRect();
                    const column = name => {
                        const node = row.querySelector(name);
                        return node ? Math.round(node.getBoundingClientRect().left - origin.left) : null;
                    };
                    return {height: Math.round(origin.height * 10) / 10, port: column('.entry-port'),
                        title: column('.entry-title'), facts: column('.entry-facts'),
                        right: Math.round(origin.right - row.querySelector('.entry-actions').getBoundingClientRect().right)};
                });
            })""")
            rows = [row for section in sections for row in section]
            self.assertGreater(len(rows), 20)
            for section in sections:
                for field in ("height", "port", "title", "facts", "right"):
                    self.assertEqual(len({row[field] for row in section}), 1, (field, section))
            # One row height page-wide, and a compact one.
            self.assertEqual(len({row["height"] for row in rows}), 1, rows)
            self.assertLessEqual(rows[0]["height"], 64)
            for width in (1280, 800, 360):
                with self.subTest(width=width):
                    await page.set_viewport_size({"width": width, "height": 900})
                    for layout in ("List", "Cards"):
                        await page.get_by_role("button", name=layout, exact=True).click()
                        overflow = await page.evaluate(
                            "() => document.documentElement.scrollWidth - document.documentElement.clientWidth")
                        self.assertLessEqual(overflow, 0, (width, layout))
                        if layout == "List":
                            # Every action lies inside the List row's actions column. The column is end-aligned
                            # and does not wrap, so a button that does not fit spills past its start edge, which
                            # `scrollWidth` does not count: compare each button's edges with the column's.
                            columns = await page.evaluate("""() => [...document.querySelectorAll('.entry-actions')]
                                .filter(node => node.getClientRects().length)
                                .map(node => {
                                    const column = node.getBoundingClientRect();
                                    const outside = [...node.querySelectorAll('button, a')]
                                        .filter(control => control.getClientRects().length)
                                        .map(control => control.getBoundingClientRect())
                                        .filter(box => box.left < column.left - 1 || box.right > column.right + 1);
                                    return [node.closest('.entry').id, node.scrollWidth, node.clientWidth,
                                        node.querySelectorAll('button, a').length, outside.length];
                                })""")
                            self.assertGreater(len(columns), 20)
                            self.assertTrue(all(column[3] for column in columns), columns)
                            self.assertEqual([column for column in columns if column[1] > column[2]], [], width)
                            self.assertEqual([column for column in columns if column[4]], [], width)

    async def test_new_controls_work_after_two_polls_and_register_once(self):
        with_drift(self.responses)
        async with self.console_page() as page:
            await page.add_init_script(f"({RECORD_LISTENERS})()")
            await self.load(page)
            first = await page.evaluate("() => window.listenerRegistrations()")
            self.assertTrue(first["ready"])
            await self.poll(page)
            await self.poll(page)
            await expect(page.locator("#last-refresh")).not_to_have_text("Never")
            after = await page.evaluate("() => window.listenerRegistrations()")
            # Polling registers nothing on the page's own elements ...
            self.assertEqual(after["static"], first["static"])
            # ... and no node, with or without an id, static or rebuilt by the polls, has a listener twice.
            self.assertEqual(after["duplicates"], [])
            self.assertEqual(first["static"].count("#search-filter:input"), 1)
            for key in UNNAMED_STATIC_CONTROLS:
                self.assertEqual(first["static"].count(key), 1, key)
            # The controls added by this task work after the polls.
            await search_box(page).fill("orchard")
            await expect(page.locator("#match-summary")).to_have_text("3 matched")
            await page.locator('[data-drift="claimed_silent"]').click()
            await expect(page.locator("#match-summary")).to_have_text("1 matched · 2 context rows shown")
            await page.get_by_label("Listener", exact=True).select_option("silent")
            await expect(page.locator("#match-summary")).to_have_text("1 matched · 2 context rows shown")
            await page.get_by_label("Listener", exact=True).select_option("all")
            await search_box(page).fill("")
            await page.locator('[data-drift="claimed_silent"]').click()
            await expect(page.locator("#match-summary")).to_have_text("")
            final = await page.evaluate("() => window.listenerRegistrations()")
            self.assertEqual((final["static"], final["duplicates"]), (first["static"], []))

    async def test_search_works_in_a_paused_tab(self):
        async with self.console_page() as page:
            await self.load(page)
            await page.get_by_role("button", name="Pause refresh").click()
            await expect(page.get_by_role("button", name="Resume refresh")).to_be_visible()
            requests = []
            page.on("request", lambda request: requests.append(request.url))
            await search_box(page).fill("orchard-web")
            await expect(page.locator("#match-summary")).to_have_text("1 matched · 2 context rows shown")
            await page.get_by_label("Process kind", exact=True).select_option("ours")
            await expect(page.locator("#match-summary")).to_have_text("1 matched · 2 context rows shown")
            await page.clock.run_for(POLL_INTERVAL_MS * 3)
            self.assertEqual(requests, [])
            # A manual refresh reads again and keeps the search and the filters.
            self.responses[PORTS]["apps"].append(claim(41071, "orchard", "Orchard cache", component="cache"))
            await page.get_by_role("button", name="Refresh now").click()
            await expect(page.locator("#match-summary")).to_have_text("1 matched · 3 context rows shown")
            self.assertTrue(requests)
            await expect(search_box(page)).to_have_value("orchard-web")
            await expect(page.get_by_label("Process kind", exact=True)).to_have_value("ours")

    async def test_standalone_leases_are_a_region_on_the_console_and_a_group_on_apps(self):
        # Two projects with leases outside a stack.
        self.responses[PORTS]["leases"].append(lease(42040, "beacon", "Beacon solo", leased=-600, expires=3000))
        server_members(self.responses)
        solo = {}
        for row in self.responses[PORTS]["leases"]:
            if not row.get("group"):
                solo.setdefault(row["project"], []).append(lease_id(row))
        self.assertEqual(sorted(solo), ["atlas", "beacon"])
        async with self.console_page() as page:
            await self.load(page)
            region = page.get_by_role("region", name="Standalone leases", exact=True)
            await expect(region).to_have_count(1)
            ids = await region.locator(".entry").evaluate_all("nodes => nodes.map(node => node.id)")
            expected = [lease_id(row) for row in self.responses[PORTS]["leases"] if not row.get("group")]
            self.assertEqual(sorted(ids), sorted(expected))
            # A stack is a group of its own, not part of the region.
            self.assertEqual(await region.locator(".group").count(), 0)
            self.assertEqual(await page.get_by_role("region", name="Standalone leases").count(), 1)
            # Searching leaves the region only with the matching leases.
            await search_box(page).fill("overdue")
            await expect(region.locator(".entry")).to_have_count(1)
            await search_box(page).fill("atlas-soak")
            await expect(page.get_by_role("region", name="Standalone leases")).to_have_count(0)
            await search_box(page).fill("")

            # Apps: in each project's Leases group the standalone leases are a group, not a landmark.
            await page.get_by_role("link", name="Apps and local ports", exact=True).click()
            await expect(page.locator("#project-rows")).to_be_visible()
            await expect(page.get_by_role("region", name="Standalone leases")).to_have_count(0)
            await expect(page.get_by_role("group", name="Standalone leases", exact=True)).to_have_count(2)
            for name, expected in solo.items():
                with self.subTest(project=name):
                    leases_part = project(page, name).get_by_role("group", name="Leases", exact=True)
                    part = leases_part.get_by_role("group", name="Standalone leases", exact=True)
                    await expect(part).to_have_count(1)
                    ids = await part.locator(".entry").evaluate_all("nodes => nodes.map(node => node.id)")
                    self.assertEqual(sorted(ids), sorted(expected))
                    self.assertEqual(await part.locator(".group").count(), 0)

    async def test_actions_and_dialogs_name_the_bind_on_a_shared_port(self):
        share_a_port(self.responses)
        server_members(self.responses)
        async with self.console_page() as page:
            await self.load(page)
            for screen in (None, "Apps and local ports"):
                with self.subTest(screen=screen or "Console"):
                    if screen:
                        await page.get_by_role("link", name=screen, exact=True).click()
                        await expect(page.locator("#project-rows")).to_be_visible()
                    names = await page.evaluate(WRITE_NAMES)
                    self.assertEqual(sorted(name for name in set(names) if names.count(name) > 1), [])
                    self.assertGreater(len(names), 40)
                    shared = [name for name in names if f"port {SHARED}" in name]
                    self.assertGreaterEqual(len(shared), 8)
                    self.assertTrue(all(" on " in name.split(f"port {SHARED}")[1][:5] for name in shared), shared)
                    # A port that is not shared keeps its short name.
                    self.assertIn("Edit beacon on port 41020", names)

            await page.get_by_role("link", name="Console", exact=True).click()
            for button, title in (
                (f"Release lease on port {SHARED} on 192.0.2.10", f"Release lease on port {SHARED} on 192.0.2.10"),
                (f"Edit lease on port {SHARED} on 192.0.2.10", f"Edit lease on port {SHARED} on 192.0.2.10"),
                (f"Renew lease on port {SHARED} on 192.0.2.10", f"Renew lease on port {SHARED} on 192.0.2.10"),
                (f"Edit shared-two on port {SHARED} on ::1", f"Edit claim on port {SHARED} on ::1 · Shared service two"),
                (f"Release shared-one on port {SHARED} on {LOOPBACK}",
                 f"Release port {SHARED} on {LOOPBACK} · Shared service one"),
                # A component's title names the component and the bind, not the service.
                (f"Edit {COMPONENT_APP} component web on port {SHARED} on {COMPONENT_BINDS['web']}",
                 f"Edit web on port {SHARED} on {COMPONENT_BINDS['web']}"),
                (f"Edit {COMPONENT_APP} component api on port {SHARED} on {COMPONENT_BINDS['api']}",
                 f"Edit api on port {SHARED} on {COMPONENT_BINDS['api']}"),
                (f"Remove component {COMPONENT_APP} component web on port {SHARED} on {COMPONENT_BINDS['web']}",
                 f"Remove component web on port {SHARED} on {COMPONENT_BINDS['web']}"),
                (f"Remove component {COMPONENT_APP} component api on port {SHARED} on {COMPONENT_BINDS['api']}",
                 f"Remove component api on port {SHARED} on {COMPONENT_BINDS['api']}"),
            ):
                with self.subTest(button=button):
                    await page.get_by_role("button", name=button, exact=True).click()
                    dialog = page.get_by_role("dialog")
                    await expect(dialog).to_have_accessible_name(title)
                    await dialog.get_by_role("button", name="Cancel").click()
                    await expect(dialog).to_be_hidden()
            # The scope sentences and the edit description name the bind too, apart from the title.
            for button, sentence, text in (
                (f"Release lease on port {SHARED} on 192.0.2.10", "#dialog-scope-summary",
                 f"Remove the lease for shared-three on port {SHARED} on 192.0.2.10 from the registry."),
                (f"Release shared-one on port {SHARED} on {LOOPBACK}", "#dialog-scope-summary",
                 f"Remove the claim for Shared service one on port {SHARED} on {LOOPBACK} from the registry."),
                (f"Edit shared-two on port {SHARED} on ::1", "#dialog-description", f"shared-two · Port {SHARED} on ::1"),
            ):
                with self.subTest(sentence=button):
                    await page.get_by_role("button", name=button, exact=True).click()
                    dialog = page.get_by_role("dialog")
                    await expect(dialog.locator(sentence)).to_contain_text(text)
                    await dialog.get_by_role("button", name="Cancel").click()
                    await expect(dialog).to_be_hidden()

    async def test_zone_conflict_links_name_the_bind_on_a_shared_port(self):
        # One project holds two binds of a port inside the red zone's range.
        ports, zones = self.responses[PORTS], self.responses[ZONES]
        ports["apps"] += [claim(42005, "twin", "Twin web", bind=LOOPBACK),
                          claim(42005, "twin", "Twin web", bind="::1", status="silent")]
        zones["conflicts"].append({"label": "legacy-range", "tier": "permanent", "port": 42005, "project": "twin"})
        async with self.console_page() as page:
            await self.load(page)
            links = entry(page, "zone-row-legacy-range").locator(".zone-conflicts a")
            await expect(links).to_have_text(
                ["Port 41020 · beacon claim", "Port 42005 on ::1 · twin claim", f"Port 42005 on {LOOPBACK} · twin claim"])
            # Each link jumps to the entry of its own bind.
            await links.nth(1).click()
            await expect(entry(page, "permanent-port-42005-__1")).to_be_focused()

    async def test_release_app_needs_the_project_to_be_in_apps(self):
        # Orchard is a project the apps read lists; fresh is one it does not yet list.
        ports = self.responses[PORTS]
        ports["apps"] += [claim(41080, "fresh", "Fresh web", component="web"),
                          claim(41081, "fresh", "Fresh api", component="api")]
        server_members(self.responses)
        self.responses[APPS]["apps"] = [app for app in self.responses[APPS]["apps"] if app["app"] != "fresh"]
        async with self.console_page() as page:
            await self.load(page)
            # Console
            orchard = page.locator("#app-groups").get_by_role("article", name="orchard", exact=True)
            fresh = page.locator("#app-groups").get_by_role("article", name="fresh", exact=True)
            await expect(orchard.get_by_role("button", name="Release app", exact=False)).to_have_count(1)
            await expect(fresh).to_be_visible()
            await expect(fresh.get_by_role("button", name=re.compile("Release app"))).to_have_count(0)
            # Apps
            await page.get_by_role("link", name="Apps and local ports", exact=True).click()
            await expect(project(page, "orchard").get_by_role("button", name=re.compile("Release app"))).to_have_count(1)
            await expect(project(page, "fresh")).to_be_visible()
            await expect(project(page, "fresh").get_by_role("button", name=re.compile("Release app"))).to_have_count(0)


# The shipped table layout measured by task 9.2 on the same fixture, viewport and
# area: docs/reviews/2026-12-05-console-density-baseline.md, "Results".
TABLE_BASELINE_FONT = "14px"
TABLE_BASELINE = {
    "apps": {"fit_from_section_top": 5, "fit_rows_only": 7, "fit_at_median_height": 8},
    "services_and_singles": {"fit_from_section_top": 3, "fit_rows_only": 4, "fit_at_median_height": 4},
    "leases": {"fit_from_section_top": 4, "fit_rows_only": 7, "fit_at_median_height": 6},
    "unclaimed": {"fit_from_section_top": 10, "fit_rows_only": 11, "fit_at_median_height": 11},
    "zones": {"fit_from_section_top": 0, "fit_rows_only": 1, "fit_at_median_height": 1},
}
NARROW_VIEWPORT = {"width": 360, "height": 780}
# 200% zoom of the desktop viewport: half the CSS pixels at twice the device scale.
ZOOMED_VIEWPORT = {"width": DENSITY_VIEWPORT["width"] // 2, "height": DENSITY_VIEWPORT["height"] // 2}
SMALL_VIEWS = (("narrow", NARROW_VIEWPORT, 1), ("200% zoom", ZOOMED_VIEWPORT, 2))
ALL_VIEWS = (("desktop", DENSITY_VIEWPORT, 1), *SMALL_VIEWS)
SCREENS = ("Console", "Apps and local ports")
# Bidirectional classes: right-to-left letters and the explicit embeddings, overrides and isolates.
BIDI_CLASSES = {"R", "AL", "RLE", "LRE", "RLO", "LRO", "PDF", "RLI", "LRI", "FSI", "PDI"}


def bidirectional(text):
    return any(unicodedata.bidirectional(char) in BIDI_CLASSES for char in text)

# Every control on the visible screen, the registry's and the page's own (search,
# filters, selects, layout, theme, refresh and sweep): whether it fits inside the
# viewport and inside every ancestor that clips it, whether a focusable element is
# invisible, and whether it has an accessible name; plus the page-wide horizontal
# overflow. The skip link waits off screen until it is focused.
REACHABILITY = """() => {
    const shown = node => node.getClientRects().length > 0;
    const tabbable = [...document.querySelectorAll('a[href], button, input, select, textarea, [tabindex]')]
        .filter(node => !node.disabled && node.tabIndex >= 0 && !node.closest('[hidden], dialog:not([open]), [inert]'));
    const controls = [...document.querySelectorAll('a[href], button, input, select')]
        .filter(node => !node.matches('.skip') && !node.closest('[hidden], dialog'));
    const registry = controls.filter(node => node.closest('#registry-rows'));
    const width = document.documentElement.clientWidth;
    const clipped = controls.filter(node => {
        const box = node.getBoundingClientRect();
        if (!box.width || !box.height || box.left < -0.5 || box.right > width + 0.5) return true;
        for (let at = node.parentElement; at; at = at.parentElement) {
            const style = getComputedStyle(at);
            if (style.overflowX === 'visible' && style.overflowY === 'visible') continue;
            const edge = at.getBoundingClientRect();
            if (box.left < edge.left - 0.5 || box.right > edge.right + 0.5) return true;
            if (style.overflowY !== 'visible' && (box.top < edge.top - 0.5 || box.bottom > edge.bottom + 0.5)) return true;
        }
        return false;
    }).map(node => node.getAttribute('aria-label') || node.textContent.trim());
    const hiddenFocus = tabbable.filter(node => {
        if (node.matches('.skip')) return false;
        const style = getComputedStyle(node);
        return !shown(node) || style.visibility !== 'visible' || Number(style.opacity) === 0;
    }).map(node => node.id || node.getAttribute('aria-label') || node.textContent.trim());
    const unnamed = controls.filter(node => !(node.getAttribute('aria-label') || node.labels?.length ||
        node.textContent.trim())).map(node => node.outerHTML.slice(0, 80));
    const page = ['#search-filter', '#kind-filter', '#listener-filter', '#theme-picker', '#refresh-now',
        '#refresh-toggle', '#sweep-button', '[data-density="cards"]', '[data-density="list"]',
        ...['claimed_silent', 'leases_expiring', 'listening_unclaimed', 'zone_conflicts'].map(key => `[data-drift="${key}"]`)];
    return {controls: registry.length, pageControls: page.filter(selector => controls.includes(document.querySelector(selector))),
            clipped, hiddenFocus, unnamed, overflow: document.documentElement.scrollWidth - width};
}"""
# The sweep section is on the Console only.
PAGE_CONTROLS = {"Console": 13, "Apps and local ports": 12}

# Visible List rows on a narrow screen: rows in one list that overlap the next,
# and value fields that clip or ellipsize their text.
NARROW_LIST_ROWS = """() => {
    const lists = [...document.querySelectorAll('#registry-rows .entries')].filter(node => node.getClientRects().length);
    const overlaps = [], cut = [], heights = [];
    for (const list of lists) {
        const rows = [...list.querySelectorAll(':scope > .entry')];
        rows.forEach((row, index) => {
            const box = row.getBoundingClientRect();
            heights.push(box.height);
            const next = rows[index + 1]?.getBoundingClientRect();
            if (next && box.bottom > next.top + 0.5) overlaps.push(`${row.id} over ${rows[index + 1].id}`);
            if (row.scrollHeight > row.clientHeight + 1) cut.push(`${row.id} overflows its row`);
            for (const field of row.querySelectorAll('.entry-name, .entry-notes, .entry-facts, .bind, .zone-ranges')) {
                const style = getComputedStyle(field);
                if (field.scrollWidth > field.clientWidth + 1 || style.textOverflow === 'ellipsis' && style.overflow !== 'visible'
                    || style.whiteSpace === 'nowrap') cut.push(`${row.id} ${field.className}`);
            }
        });
    }
    return {rows: heights.length, overlaps, cut, tallest: Math.max(...heights), shortest: Math.min(...heights)};
}"""

# Each visible entry's isolated text, keyed by its port and bind, or by its label
# for a red zone.
ISOLATED_ENTRY_TEXT = """() => {
    const found = {};
    for (const entry of document.querySelectorAll('#registry-rows .entry')) {
        if (!entry.getClientRects().length) continue;
        const port = entry.matches('.zone-entry') ? 'zone' : entry.querySelector('.entry-port .port')?.textContent;
        const bind = entry.matches('.zone-entry') ? entry.id.replace(/^zone-row-/, '')
            : entry.querySelector('.entry-port .bind')?.textContent;
        const texts = [...entry.querySelectorAll('bdi')]
            .filter(node => node.dir === 'auto' && node.childElementCount === 0)
            .map(node => node.textContent);
        (found[`${port}/${bind}`] ??= []).push(...texts);
    }
    return found;
}"""


class DenseTests(ConsoleTestCase):
    def setUp(self):
        super().setUp()
        self.expected = seed_scale_case(self.troll, DENSE)

    async def test_no_two_write_buttons_share_a_name_on_the_dense_registry(self):
        async with self.console_page() as page:
            await open_scale_console(page, self.troll, self.expected)
            ports = (await page.evaluate("async () => (await fetch('/dashboard/api/v1/ports', {headers: {'X-Troll-Token': token}})).json()"))
            rows = ports["apps"] + ports["services"] + ports["leases"] + ports["unregistered"]
            ports_seen = [row["port"] for row in rows]
            # The dense registry shares ports only between unclaimed sockets, whose Claim names
            # always carry the bind. Allocations that share a port are checked on the synthetic
            # registry by PresentationTests.test_actions_and_dialogs_name_the_bind_on_a_shared_port.
            self.assertTrue([port for port in set(ports_seen) if ports_seen.count(port) > 1])
            for screen in (None, "Apps and local ports"):
                with self.subTest(screen=screen or "Console"):
                    if screen:
                        await page.get_by_role("link", name=screen, exact=True).click()
                        await expect(page.locator("#project-rows")).to_be_visible()
                    names = await page.evaluate(WRITE_NAMES)
                    self.assertGreater(len(names), 100)
                    self.assertEqual(sorted(name for name in set(names) if names.count(name) > 1), [])

    # -- Task 9.5: density and access on the dense registry -----------------

    async def dense_page(self, viewport, scale=1):
        context = await self.browser.new_context(viewport=viewport, device_scale_factor=scale)
        self.addAsyncCleanup(context.close)
        page = await context.new_page()
        page.set_default_timeout(WAIT_SECONDS * 1_000)
        await open_scale_console(page, self.troll, self.expected)
        return page

    async def test_list_fits_the_table_baseline_in_the_same_area(self):
        page = await self.dense_page(DENSITY_VIEWPORT)
        self.assertEqual(await page.evaluate("getComputedStyle(document.documentElement).fontSize"),
                         TABLE_BASELINE_FONT)
        measured = {}
        for layout in ("Cards", "List"):
            await page.get_by_role("button", name=layout, exact=True).click()
            await expect(page.locator("#registry-rows")).to_have_class(
                "list-view" if layout == "List" else re.compile(r"^(?!.*list-view)"))
            measured[layout] = await measure_entry_density(page)
        print(f"\nDensity, {DENSITY_VIEWPORT['width']} x {DENSITY_VIEWPORT['height']}, "
              f"{DENSITY_AREA_PX} px area: {json.dumps(measured, sort_keys=True)}")
        for section, baseline in TABLE_BASELINE.items():
            listed = measured["List"][section]
            with self.subTest(section=section):
                self.assertEqual(listed["entries"], self.expected["sections"][section]["entries"])
                self.assertEqual(listed["max_entries_per_row"], 1)
                for figure, table in baseline.items():
                    self.assertGreaterEqual(listed[figure], table - 1, figure)

    async def test_narrow_and_zoomed_layouts_keep_every_action_reachable(self):
        for label, viewport, scale in SMALL_VIEWS:
            page = await self.dense_page(viewport, scale)
            for screen in SCREENS:
                await self.show_screen(page, screen)
                for layout in ("Cards", "List"):
                    with self.subTest(view=label, screen=screen, layout=layout):
                        await page.get_by_role("button", name=layout, exact=True).click()
                        found = await page.evaluate(REACHABILITY)
                        self.assertGreater(found["controls"], 100)
                        self.assertEqual(len(found["pageControls"]), PAGE_CONTROLS[screen])
                        self.assertLessEqual(found["overflow"], 0)
                        self.assertEqual(found["clipped"], [])
                        self.assertEqual(found["hiddenFocus"], [])
                        self.assertEqual(found["unnamed"], [])
                        if layout == "List":
                            await self.check_narrow_list_rows(page)
            for screen in SCREENS:
                with self.subTest(view=label, screen=screen, check="keyboard"):
                    await self.check_keyboard_dialog_and_skip_link(page, screen)
            await page.emulate_media(reduced_motion="reduce", forced_colors="active")
            for screen in SCREENS:
                await self.show_screen(page, screen)
                for layout in ("Cards", "List"):
                    with self.subTest(view=label, screen=screen, layout=layout, check="reduced motion and forced colours"):
                        await page.get_by_role("button", name=layout, exact=True).click()
                        found = await page.evaluate(REACHABILITY)
                        self.assertGreater(found["controls"], 100)
                        self.assertLessEqual(found["overflow"], 0)
                        self.assertEqual((found["clipped"], found["hiddenFocus"]), ([], []))
                        self.assertEqual(await page.evaluate("() => document.getAnimations().length"), 0)

    async def show_screen(self, page, screen):
        await page.get_by_role("link", name=screen, exact=True).click()
        await expect(page.locator("#screen-title")).to_have_text("Port registry" if screen == "Console" else screen)

    async def check_narrow_list_rows(self, page):
        """The narrow-screen List rule: rows grow to show whole values and do not overlap."""
        rows = await page.evaluate(NARROW_LIST_ROWS)
        self.assertGreater(rows["rows"], 50)
        self.assertEqual(rows["overlaps"], [])
        self.assertEqual(rows["cut"], [])
        # Some long fixture values wrap onto more lines: the rows are not one fixed height.
        self.assertGreater(rows["tallest"], rows["shortest"])
        entry = page.locator("#registry-rows .entry:visible").first
        await entry.get_by_role("button").first.focus()
        self.assertEqual(await entry.evaluate("node => getComputedStyle(node, '::before').content"), "none")

    async def check_keyboard_dialog_and_skip_link(self, page, screen):
        await self.show_screen(page, screen)
        await page.get_by_role("button", name="List", exact=True).click()
        # The first control after the skip link, then one step back by keyboard.
        await page.locator("#theme-picker").focus()
        await page.keyboard.press("Shift+Tab")
        skip = page.get_by_role("link", name="Skip to registry")
        await expect(skip).to_be_focused()
        await expect(skip).to_be_in_viewport()
        await page.keyboard.press("Enter")
        await expect(page.locator("#console")).to_be_focused()
        rows = "#lease-rows" if screen == "Console" else "#project-rows"
        opener = page.locator(f"{rows} .entry").last.get_by_role("button", name=re.compile(r"^(Release|Remove) "))
        await opener.focus()
        await page.keyboard.press("Enter")
        dialog = page.get_by_role("dialog")
        await expect(dialog).to_be_visible()
        await expect(dialog.get_by_role("button", name="Cancel")).to_be_focused()
        await expect(dialog.get_by_role("button", name="Cancel")).to_be_in_viewport()
        await page.keyboard.press("Escape")
        await expect(dialog).to_be_hidden()
        await expect(opener).to_be_focused()
        self.assertTrue(await opener.evaluate("node => node.matches(':focus-visible')"))
        self.assertGreaterEqual(float(await opener.evaluate("node => parseFloat(getComputedStyle(node).outlineWidth)")), 2)

    async def test_keyboard_operates_the_last_entry_and_a_middle_stack(self):
        for label, viewport, scale in ALL_VIEWS:
            with self.subTest(view=label):
                await self.keyboard_operates_the_last_entry_and_a_middle_stack(await self.dense_page(viewport, scale))

    async def keyboard_operates_the_last_entry_and_a_middle_stack(self, page):
        # The last lease stands in for the page's last entry; the last unregistered socket,
        # whose one action opens the Claim form prefilled with its port and bind, is the
        # third target. The red zones after them are not matched by the search.
        last = page.locator("#lease-rows .entry").last
        port = await last.locator(".entry-port .port").inner_text()
        release = await last.get_by_role("button", name=re.compile(r"^Release lease ")).get_attribute("aria-label")
        stacks = page.locator("#lease-rows article.group")
        count = await stacks.count()
        self.assertGreaterEqual(count, 3)
        renew = stacks.nth(count // 2).get_by_role("button", name=re.compile(r"^Renew stack "))
        group = (await renew.get_attribute("aria-label")).removeprefix("Renew stack ")
        socket = page.locator("#unregistered-rows .entry").last
        socket_port = await socket.locator(".entry-port .port").inner_text()
        socket_bind = await socket.locator(".entry-port .bind").inner_text()
        claim_name = f"Claim unregistered port {socket_port} on {socket_bind}"
        # The targets are pinned by name before the search changes the rows.
        for term, name, title, prefilled in (
            (port, release, re.compile(rf"^Release lease on port {port}( on \S+)?$"), {}),
            (group, f"Renew stack {group}", f"Renew stack {group}", {}),
            (socket_port, claim_name, "Claim port", {"#field-port": socket_port, "#field-bind": socket_bind}),
        ):
            with self.subTest(search=term):
                target = page.get_by_role("button", name=name, exact=True)
                box = search_box(page)
                await box.focus()
                await page.keyboard.press("Control+A")
                await page.keyboard.type(term)
                await expect(target).to_be_visible()
                for _ in range(200):
                    await page.keyboard.press("Tab")
                    if await page.evaluate("() => document.activeElement.getAttribute('aria-label')") == name:
                        break
                await expect(target).to_be_focused()
                await page.keyboard.press("Enter")
                dialog = page.get_by_role("dialog")
                await expect(dialog).to_be_visible()
                await expect(dialog).to_have_accessible_name(title)
                for field, value in prefilled.items():
                    await expect(dialog.locator(field)).to_have_value(value)
                await page.keyboard.press("Escape")
                await expect(dialog).to_be_hidden()
                await expect(target).to_be_focused()
        await search_box(page).fill("")

    async def test_scroll_and_focus_survive_a_refresh(self):
        for label, viewport, scale in ALL_VIEWS:
            page = await self.dense_page(viewport, scale)
            for layout in ("Cards", "List"):
                with self.subTest(view=label, layout=layout):
                    await page.get_by_role("button", name=layout, exact=True).click()
                    target = page.locator("#lease-rows .entry").nth(10).get_by_role("button", name=re.compile(r"^Edit "))
                    await target.focus()
                    await target.evaluate("node => node.scrollIntoView({block: 'center'})")
                    key = await target.get_attribute("data-focus-key")
                    self.assertTrue(key)
                    before = await page.evaluate("() => window.scrollY")
                    self.assertGreater(before, 0)
                    stamp = await page.locator("#last-refresh").get_attribute("datetime")
                    await page.evaluate("() => refresh({fresh: true})")
                    await expect(page.locator("#last-refresh")).not_to_have_attribute("datetime", stamp)
                    self.assertEqual(await page.evaluate("() => document.activeElement.dataset.focusKey"), key)
                    self.assertLessEqual(abs(await page.evaluate("() => window.scrollY") - before), 1)

    async def test_bidirectional_text_stays_isolated_at_scale(self):
        page = await self.dense_page(DENSITY_VIEWPORT)
        texts, kinds = {}, set()

        def expect_text(where, text, kind):
            if text and bidirectional(text):
                texts.setdefault(where, set()).add(text)
                kinds.add(kind)

        listeners = self.expected["listener_view"]["registered"]
        for entry in self.expected["entries"].values():
            where = (str(entry["port"]), entry["bind"])
            if entry["section"] != "apps":
                expect_text(where, entry["text"], "service or purpose")
            expect_text(where, entry.get("claimed_by"), "claim owner")
            expect_text(where, entry.get("holder"), "lease holder")
            for owner in entry.get("owners") or []:
                expect_text(where, owner["name"], "unclaimed process owner")
            for listener in listeners.get(f"{entry['port']}/{entry['bind']}", {}).get("listeners", []):
                for owner in listener["owners"]:
                    expect_text(where, owner["name"], "registered process owner")
        zone_texts = {}
        for label, zone in self.expected["zones"].items():
            if bidirectional(zone["reason"]):
                zone_texts[("zone", label)] = {zone["reason"]}
        self.assertEqual(kinds, {"service or purpose", "claim owner", "lease holder", "unclaimed process owner",
                                 "registered process owner"})
        self.assertTrue(zone_texts)
        # The texts carry their own isolates and overrides: the comparison keeps them.
        self.assertTrue(any("\u2067" in text for found in texts.values() for text in found))
        self.assertTrue(any("\u202e" in text for found in texts.values() for text in found))
        for screen in SCREENS:
            with self.subTest(screen=screen):
                await self.show_screen(page, screen)
                shown = await page.evaluate(ISOLATED_ENTRY_TEXT)
                # Red zones are listed on the Console only.
                expected = texts | zone_texts if screen == "Console" else texts
                missing = {where: sorted(found - set(shown.get(f"{where[0]}/{where[1]}", [])))
                           for where, found in expected.items()}
                self.assertEqual({where: left for where, left in missing.items() if left}, {})
                self.assertGreaterEqual(len(texts), 10)
