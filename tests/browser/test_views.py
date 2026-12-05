"""The shared Cards / List renderer on the Console, in Chromium."""

import re
from datetime import datetime, timedelta, timezone
from urllib.parse import parse_qs, urlsplit

from playwright.async_api import expect

from fixture import CLAIM_PORT, LOOPBACK, RELEASE_APP
from test_console import (
    CLAIM_PATH,
    LISTED_PORTS_EFFECT,
    PORTS,
    ConsoleTestCase,
    expect_release_description,
    mutations_from,
)


DRIFT = "/api/v1/drift"
APPS = "/api/v1/apps"
ZONES = "/api/v1/zones"
DENSITY_KEY = "troll.console.density"
POLL_INTERVAL_MS = 5_000
START = datetime(2026, 1, 1, 11, 59, tzinfo=timezone.utc)
NOW = datetime(2026, 1, 1, 12, 0, tzinfo=timezone.utc)
LONG_SERVICE = "Archive " + "replication " * 9 + "שלום"
LONG_DEPENDENTS = [f"dependent-project-{index}" for index in range(8)]
LONG_CONTAINER = "long-values-container-" + "x" * 60
LONG_RANGES = [f"{start}-{start + 9}" for start in range(45000, 45120, 10)]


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
    return Object.fromEntries(Object.entries(now).map(([name, nodes]) => [name,
        nodes.length === window.viewNodes[name].length &&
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


class SyntheticViewTests(ConsoleTestCase):
    async def asyncSetUp(self):
        await super().asyncSetUp()
        self.responses = synthetic_registry()

    async def load(self, page, *, density=None, paused_clock=True, path=""):
        async def respond(route):
            if route.request.method != "GET":
                await route.abort()
                return
            path = route.request.url.removeprefix(self.troll.origin)
            await route.fulfill(json=self.responses[path])

        await page.route(f"{self.troll.origin}/api/v1/**", respond)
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
            await expect(listener.get_by_role("button")).to_have_count(1)
            await expect(listener.get_by_role("button")).to_have_accessible_name(
                f"Claim unregistered port 43010 on {LOOPBACK}")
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
        async with self.console_page() as page:
            await self.load(page)
            claimed = entry(page, "permanent-port-41021-0-0-0-0")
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
            for node in (notes, facts, ranges):
                self.assertFalse(await node.evaluate(clipped))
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
            ):
                with self.subTest(value=await owner.get_attribute("id")):
                    await page.mouse.move(0, 0)
                    await page.locator("main > h1").click()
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

            await page.route(f"{self.troll.origin}{PORTS}", unavailable)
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
        async with self.console_page() as page:
            await self.load(page)
            await page.get_by_role("button", name="List", exact=True).click()
            await page.mouse.move(0, 0)
            node = entry(page, f"lease-port-42019-127-0-0-1-{crowded['leased_at']}")
            facts = node.locator(".entry-facts")
            await expect(facts.locator("a.row-note")).to_have_count(2)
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
            await expect(component).to_have_class("entry match")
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
            heading = page.locator("main > h1")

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
            self.assertEqual(await console_link.get_attribute("href"), "/")
            await expect(project(page, "orchard")).to_be_visible()
            await expect(page.locator("#no-claim").get_by_role("heading", name="No claim")).to_be_visible()

            await page.evaluate(COUNT_ROUTING)
            requests = []
            page.on("request", lambda request: requests.append(request.url))
            # The keyboard switches screens in place, with a history entry, against the snapshot.
            await console_link.focus()
            await page.keyboard.press("Enter")
            await expect_screen("console")
            self.assertEqual(page.url, self.troll.origin + "/")
            await expect(console_link).to_be_focused()
            await page.keyboard.press("Tab")
            await expect(apps_link).to_be_focused()
            await page.keyboard.press("Enter")
            await expect_screen("apps")
            self.assertEqual(page.url, self.troll.origin + APPS_SCREEN)
            self.assertEqual(await page.evaluate("() => window.routed"), 2)

            await page.go_back()
            await expect_screen("console")
            self.assertEqual(page.url, self.troll.origin + "/")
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
            await expect(page.locator("main")).to_be_focused()

        with self.subTest(deep_link="project fragment"):
            async with self.console_page() as page:
                await self.load(page, path=APPS_SCREEN + "#apps-project-beacon")
                beacon = project(page, "beacon")
                await expect(beacon.get_by_role("heading", name="beacon", exact=True)).to_be_focused()
                await expect(beacon.get_by_role("heading", name="beacon", exact=True)).to_be_in_viewport()

        with self.subTest(deep_link="unknown screen"):
            async with self.console_page() as page:
                await self.load(page, path="/?screen=other#nothing-here")
                await expect(page.locator("main > h1")).to_have_text("Port registry")
                await expect(page.locator("#apps-screen")).to_be_hidden()

    async def test_apps_project_with_claims_and_leases_scopes_release_app(self):
        server_members(self.responses)
        async with self.console_page() as page:
            writes = mutations_from(page)
            await self.load(page, path=APPS_SCREEN)
            beacon = project(page, "beacon")
            await expect(beacon.locator(":scope > .group-head .small")).to_have_text("1 claim · 2 leases · 1 listening")
            claims = beacon.get_by_role("region", name="Claims", exact=True)
            leases = beacon.get_by_role("region", name="Leases", exact=True)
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
            await expect(atlas.get_by_role("region", name="Claims", exact=True)).to_have_count(0)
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
            await expect(listener.get_by_role("button")).to_have_accessible_name(
                f"Claim unregistered port 43010 on {LOOPBACK}")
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
            await expect(web).to_have_class("entry match")
            await expect(web.locator(".match-note")).to_have_text("Matches filter")
            for context in ("permanent-port-41011-127-0-0-1", "permanent-port-41012-__1"):
                await expect(entry(page, context)).to_have_class("entry")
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
            await expect(entry(page, "permanent-port-41020-127-0-0-1")).to_have_class("entry")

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
                self.assertEqual(page.url, self.troll.origin + "/")

            with self.subTest(jump="stack, Console to Apps"):
                link = page.get_by_role("link", name="Show stack beacon-preview in Apps and local ports", exact=True)
                self.assertEqual(await link.get_attribute("href"), APPS_SCREEN + "#stack-group-beacon-preview")
                await link.click()
                await expect(page.locator("main > h1")).to_have_text("Apps and local ports")
                heading = project(page, "beacon").locator('[id="stack-group-beacon-preview"]')
                await expect(heading).to_be_focused()
                self.assertEqual(page.url, self.troll.origin + APPS_SCREEN + "#stack-group-beacon-preview")
                await page.go_back()
                await expect(page.locator("main > h1")).to_have_text("Port registry")

            with self.subTest(jump="project, Console to Apps"):
                await page.get_by_role("link", name="Show orchard in Apps and local ports", exact=True).click()
                await expect(project(page, "orchard").get_by_role("heading", name="orchard", exact=True)).to_be_focused()

            with self.subTest(jump="zone, Apps to Console, clearing a filter"):
                # Under "Listener unknown" no conflicting allocation matches, so the
                # Console hides the zone until the jump clears the filter.
                await page.get_by_label("Listener", exact=True).select_option("unknown")
                await expect(project(page, "beacon")).to_have_count(0)
                link = entry(page, "permanent-port-41011-127-0-0-1").get_by_role("link", name="legacy-range", exact=True)
                self.assertEqual(await link.get_attribute("href"), "/#zone-row-legacy-range")
                await link.click()
                await expect(page.locator("main > h1")).to_have_text("Port registry")
                await expect(entry(page, "zone-row-legacy-range")).to_be_focused()
                await expect(page.get_by_label("Listener", exact=True)).to_have_value("all")
                self.assertEqual(page.url, self.troll.origin + "/#zone-row-legacy-range")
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
            link = page.get_by_role("link", name="Show rows in Apps and local ports", exact=True)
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
            await page.get_by_role("link", name="Show stack beacon-preview in Apps and local ports", exact=True).click()
            await expect(project(page, "beacon").locator('[id="stack-group-beacon-preview"]')).to_be_focused()
            await page.get_by_role("link", name="Console", exact=True).click()
            await expect(page.locator("main > h1")).to_have_text("Port registry")
            # The stack is released elsewhere; the history entry still names it.
            ports = self.responses[PORTS]
            ports["leases"] = [row for row in ports["leases"] if row.get("group") != "beacon-preview"]
            await self.poll(page)
            listener = page.get_by_label("Listener", exact=True)
            await listener.select_option("silent")
            edit = page.get_by_role("button", name="Edit lease on port 42012", exact=True)
            await edit.focus()
            await page.go_back()
            await expect(page.locator("main > h1")).to_have_text("Apps and local ports")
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

    async def test_back_under_an_open_dialog_waits_for_it_to_close(self):
        server_members(self.responses)
        async with self.console_page() as page:
            writes = mutations_from(page)
            await self.load(page, path="/#zone-row-legacy-range")
            zone = entry(page, "zone-row-legacy-range")
            await expect(zone).to_be_focused()
            await page.get_by_role("link", name="Apps and local ports", exact=True).click()
            heading = page.locator("main > h1")
            await expect(heading).to_have_text("Apps and local ports")

            # Back under an open draft keeps the screen and the draft until close.
            edit = project(page, "beacon").get_by_role("button", name="Edit beacon on port 41020", exact=True)
            await edit.click()
            dialog = page.get_by_role("dialog")
            await expect(dialog).to_have_accessible_name("Edit claim on port 41020 · Beacon dashboard")
            service = dialog.get_by_label("Service description", exact=True)
            await service.fill("Draft kept across Back")
            await page.go_back()
            self.assertTrue(page.url.endswith("/#zone-row-legacy-range"))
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
            self.assertEqual(page.url, self.troll.origin + "/")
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
            await expect(page.locator("main")).to_be_focused()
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
            await expect(dialog).to_have_accessible_name("Edit worker")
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
            await expect(group.get_by_role("region", name="Claims", exact=True).locator(".entry")).to_have_count(2)
            await expect(group.get_by_role("region", name="Leases", exact=True).locator(".entry")).to_have_count(1)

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
            await expect(group.get_by_role("region", name="Claims", exact=True)).to_have_count(0)
            await expect(group.get_by_role("button", name=re.compile(r"^(Release app|Add components)"))).to_have_count(0)
            await expect(page.locator("main > h1")).to_have_text("Apps and local ports")
