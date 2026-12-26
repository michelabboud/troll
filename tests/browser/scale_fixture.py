"""A small and a dense synthetic registry for the console browser tests.

Built on `fixture.py`: the registry is seeded through the troll CLI inside the
isolated home, XDG directories and registry that `running_troll()` creates,
and the service is the same `troll serve --port 0` process. Nothing here
changes `fixture.py`.

    with running_scale_troll(DENSE) as (troll, expected):
        ...                                    # troll is a fixture.TrollFixture
        await open_scale_console(page, troll, expected)

`expected` is a plain, JSON-serialisable dict that the seeding code builds in
the same pass that runs the CLI, so it cannot drift from what was seeded:

    case          "small" or "dense"
    sections      entry counts per section: apps, services_and_singles, leases,
                  unclaimed, zones
    entries       every port entry by key: section, tier, project, component,
                  port, bind, listener state, the literal text it carries
    named         lists of entry keys: hostile, bidirectional, long,
                  unknown_status, listening, shared_services,
                  one_member_stacks, multi_member_stacks, expiring_leases,
                  overlapping_zone_ports
    zones         per label: ports, enabled, reason, conflicting entry keys
    drift         the four counts the summary shows
    listener_view the controlled listener data that `open_scale_console` serves

The CLI cannot create an unknown listener status, and the host's real sockets
would make the unregistered section differ on every machine. So the listener
half of the dashboard snapshot's ports and drift objects is a controlled
overlay: Playwright routes fetch the real response and replace only the listener status, the
listeners, the unregistered sockets and the two drift lists that depend on
them. Registry rows, tags, zones, apps and lease timing stay as the service
reports them. Lease ports are chosen by troll's allocator and are read back
from its reply; every other port is pinned by the fixture.

Run `python tests/browser/scale_fixture.py` from the repository root to print
the density measurement of the console's Cards view as JSON, or
`python tests/browser/scale_fixture.py List` for the List view.
"""

import asyncio
import json
import subprocess
import sys
import unicodedata
from contextlib import contextmanager
from dataclasses import dataclass

from fixture import CLAIM_PORT, CLAIM_PROJECT, CLAIM_SERVICE, LOOPBACK, WAIT_SECONDS, running_troll
from test_console import SNAPSHOT


SMALL = "small"
DENSE = "dense"
PORTS = "/dashboard/api/v1/ports"
DRIFT = "/dashboard/api/v1/drift"
ZONES = "/dashboard/api/v1/zones"

APP_PORT_BASE = 48100  # app i, component j: base + 10 * i + j
LEGACY_PORT_BASE = 48300
SERVICE_PORT_BASE = 48500
UNCLAIMED_PORT_BASE = 49100
UNCLAIMED_ID_BASE = 9_000_100
LISTENER_PID_BASE = 40_000

SECTIONS = ("apps", "services_and_singles", "leases", "unclaimed", "zones")
STATE_LABELS = {"listening": "Listening", "silent": "Silent", "unknown": "Listener unknown"}
EXPIRING_SECONDS = 2 * 3600
LEASE_DURATIONS = (("15m", 900), ("90m", 5400), ("3h", 10800), ("12h", 43200), ("3d", 259200))
APP_COMPONENTS = ("web", "api", "db:service", "worker", "cache:service", "admin")
STACK_COMPONENTS = ("web", "api", "worker", "db", "cache")
LISTENER_KINDS = ("ours", "third-party", "system", "unknown")

# What the registry reports for a row, in the order rows are seeded. Every
# state the console labels appears early, so the small case has each of them.
# `None` omits the field, an unfamiliar value is read as unknown.
STATUS_CYCLE = ("unknown", "silent", "listening", "silent", None, "silent",
                "listening", "future-status", "silent", "silent")


@dataclass(frozen=True)
class Layout:
    app_components: tuple  # components per app
    legacy: int            # single claims without a component
    services: int
    leases: int            # standalone leases
    stacks: tuple          # members per temporary stack
    unclaimed: int         # listeners with no claim
    zones: int


LAYOUTS = {
    SMALL: Layout((2,), 2, 2, 2, (2, 1), 3, 2),
    DENSE: Layout((5, 4, 4, 4, 3, 3, 3, 2), 20, 12, 14, (3, 3, 3, 4, 2, 1, 1), 28, 4),
}

# Synthetic text for the fields the registry accepts as free text (at most 120
# characters, no control characters). Bidirectional marks are written as
# escapes so no control character appears in this source file.
_ARABIC = "\u062e\u062f\u0645\u0629 \u200fAPI\u200f \u0627\u0644\u0648\u0627\u062c\u0647\u0629 (frontend)"
_HEBREW = "\u05e9\u05e8\u05ea \u200fcache\u200f \u05de\u05d4\u05d9\u05e8 \u202bend\u202c"
_OVERRIDE = "Report \u202etxt.exe\u202c final \u2067mixed\u2069 text"
TEXTS = (
    ("hostile", "<img src=x onerror=alert(1)>"),
    ("bidirectional", _ARABIC),
    ("plain", "Plain service text"),
    ("long", ("Long descriptive service name that wraps across several lines " * 3)[:120]),
    ("bidirectional", _OVERRIDE),
    ("hostile", "{{TROLL_PORT}} ${7*7} javascript:alert(1)"),
    ("long", ("UnbrokenServiceNameWithoutAnySpace" * 4)[:120]),
    ("bidirectional", _HEBREW),
    ("hostile", '"><script>alert(document.domain)</script>'),
    ("hostile", "<style>body{display:none}</style><a href='https://example.invalid/x'>link</a>"),
    ("hostile", "&lt;b&gt;bold&lt;/b&gt; &amp; <b>bold</b>"),
    ("plain", "Second plain service text"),
)
HOLDERS = ("scale-agent", "scale-ci-runner", _ARABIC, "scale-holder-" + "x" * 50)
OWNER_NAMES = ("node", "postgres", "<b>proc</b>", _HEBREW, "python3", "x" * 60, "redis-server")
BIND_CYCLE = (LOOPBACK, LOOPBACK, LOOPBACK, LOOPBACK, "0.0.0.0", LOOPBACK, "::1")


def _text(index: int) -> tuple[str, str]:
    kind, text = TEXTS[index % len(TEXTS)]
    if not 1 <= len(text) <= 120 or any(unicodedata.category(char) == "Cc" for char in text):
        raise ValueError("text must satisfy the registry's free-text field rules")
    return kind, text


def _expiry(index: int) -> tuple[str, int]:
    return LEASE_DURATIONS[index % len(LEASE_DURATIONS)]


def _run(troll, *args: str, holder: str | None = None) -> str:
    env = {**troll.env, "TROLL_HOLDER": holder} if holder else troll.env
    result = subprocess.run(
        troll.command(*args), cwd=troll.directory, env=env, stdin=subprocess.DEVNULL,
        capture_output=True, timeout=WAIT_SECONDS,
    )
    if result.returncode:
        detail = result.stderr.decode(errors="replace").strip()[:200]
        raise RuntimeError(f"troll {args[0]} exited with status {result.returncode}: {detail}")
    return result.stdout.decode()


def _zone_ports(spec: str) -> set[int]:
    ports = set()
    for part in spec.split(","):
        low, _, high = part.partition("-")
        ports.update(range(int(low), int(high or low) + 1))
    return ports


def _zone_definitions():
    return (
        ("scale-zone-a", "48100-48125", _ARABIC, True),
        ("scale-zone-b", "48101-48150,48300", "<b>zone b</b> {{TROLL_PORT}}", True),
        ("scale-zone-c", "48140-48160", TEXTS[3][1], False),
        ("scale-zone-d", "48500-48503", "Plain zone reason", True),
    )


class _Seeder:
    def __init__(self, troll, layout: Layout):
        self.troll = troll
        self.layout = layout
        self.entries: list[dict] = []

    def add(self, section, tier, kind, project, port, bind, *, key=None, **fields) -> dict:
        entry = {
            "key": key or f"{kind}:{project}" + (f"/{fields['component']}" if fields.get("component") else ""),
            "section": section, "tier": tier, "kind": kind, "project": project, "component": None,
            "port": port, "bind": bind, "text": "", "text_kind": "plain", "used_by": [],
            "container": None, "web": None, "stack": None, "stack_size": None, "expires_in": None,
            **fields,
        }
        self.entries.append(entry)
        return entry

    def apps(self):
        for index, count in enumerate(self.layout.app_components):
            project = f"scale-app-{index + 1:02d}"
            names = APP_COMPONENTS[:count]
            pins = [f"{name.split(':')[0]}={APP_PORT_BASE + 10 * index + offset}" for offset, name in enumerate(names)]
            args = ["app", "reserve", project, "--components", ",".join(names), "--bind", LOOPBACK]
            for pin in pins:
                args += ["--port", pin]
            _run(self.troll, *args)
            for offset, name in enumerate(names):
                component, _, role = name.partition(":")
                self.add("apps", "permanent", "app-component", project, APP_PORT_BASE + 10 * index + offset,
                         LOOPBACK, component=component, role=role or "app", text=component)

    def legacy(self):
        self.add("services_and_singles", "permanent", "legacy", CLAIM_PROJECT, CLAIM_PORT, LOOPBACK,
                 text=CLAIM_SERVICE, role="app")
        for index in range(self.layout.legacy):
            project, port, bind = f"scale-legacy-{index + 1:02d}", LEGACY_PORT_BASE + index, BIND_CYCLE[index % 7]
            text_kind, text = _text(index)
            args = ["claim", str(port), "--project", project, "--service", text, "--bind", bind]
            web = None
            if index % 5 == 0:
                web = {"path": "/admin", "scheme": "http"}
                args += ["--web", "/admin"]
            elif index % 5 == 2:
                web = {"path": "/console/", "scheme": "https"}
                args += ["--web", "/console/", "--web-scheme", "https"]
            _run(self.troll, *args, holder=HOLDERS[index % len(HOLDERS)])
            self.add("services_and_singles", "permanent", "legacy", project, port, bind,
                     text=text, text_kind=text_kind, role="app", web=web, claimed_by=HOLDERS[index % len(HOLDERS)])

    def services(self):
        for index in range(self.layout.services):
            project, port = f"scale-svc-{index + 1:02d}", SERVICE_PORT_BASE + index
            text_kind, text = _text(index + 3)
            used_by = {0: 6, 1: 2, 2: 12}.get(index, 0)
            consumers = [f"scale-consumer-{n + 1:02d}" for n in range(used_by)]
            container = f"scale-container-{index + 1:02d}" if index % 3 == 0 else None
            args = ["claim", str(port), "--project", project, "--service", text, "--role", "service",
                    "--bind", LOOPBACK]
            if consumers:
                args += ["--used-by", ",".join(consumers)]
            if container:
                args += ["--container", container]
            _run(self.troll, *args)
            self.add("services_and_singles", "permanent", "service", project, port, LOOPBACK, text=text,
                     text_kind=text_kind, role="service", used_by=consumers, container=container)

    def leases(self):
        for index in range(self.layout.leases):
            project = f"scale-lease-{index + 1:02d}"
            text_kind, text = _text(index + 5)
            duration, seconds = _expiry(index)
            holder = HOLDERS[index % len(HOLDERS)]
            reply = json.loads(_run(self.troll, "lease", "--project", project, "--purpose", text, "--for",
                                    duration, "--bind", LOOPBACK, "--json", holder=holder))
            self.add("leases", "lease", "lease", project, reply["port"], LOOPBACK, text=text,
                     text_kind=text_kind, expires_in=seconds, holder=holder)

    def stacks(self):
        for index, size in enumerate(self.layout.stacks):
            project = f"scale-stack-{index + 1:02d}"
            text_kind, text = _text(index + 8)
            duration, seconds = _expiry(index + 2)
            components = STACK_COMPONENTS[:size]
            reply = json.loads(_run(self.troll, "lease", "--project", project, "--purpose", text, "--group",
                                    ",".join(components), "--for", duration, "--bind", LOOPBACK, "--json"))
            assert [row["component"] for row in reply["leases"]] == list(components)
            for row in reply["leases"]:
                self.add("leases", "lease", "stack-member", project, row["port"], LOOPBACK,
                         component=row["component"], text=text, text_kind=text_kind, stack=project,
                         stack_size=size, expires_in=seconds)

    def zones(self) -> dict:
        allocations = [entry for entry in self.entries if entry["tier"] != "unregistered"]
        zones = {}
        for label, ports, reason, enabled in _zone_definitions()[: self.layout.zones]:
            args = ["zone", "add", label, "--ports", ports, "--reason", reason]
            _run(self.troll, *args, *([] if enabled else ["--disabled"]))
            covered = _zone_ports(ports)
            zones[label] = {
                "ports": ports.split(","), "enabled": enabled, "reason": reason,
                "conflicts": [e["key"] for e in allocations if enabled and e["port"] in covered],
            }
        return zones

    def unclaimed(self):
        for index in range(self.layout.unclaimed):
            kind = LISTENER_KINDS[index % 4]
            owners = [] if index % 4 == 3 else [
                {"pid": LISTENER_PID_BASE + 1000 + index, "name": OWNER_NAMES[index % len(OWNER_NAMES)]}]
            bind = "0.0.0.0" if index % 5 == 4 else (LOOPBACK, "::1")[index % 2]
            port = UNCLAIMED_PORT_BASE + index // 2 * 3
            self.add("unclaimed", "unregistered", "unclaimed", None, port, bind, key=f"unclaimed:{port}/{bind}",
                     id=str(UNCLAIMED_ID_BASE + index), listener_kind=kind, owners=owners, state="listening")


def _assign_listener_states(entries: list[dict]) -> dict:
    registered, listening = {}, 0
    for index, entry in enumerate([e for e in entries if e["tier"] != "unregistered"]):
        status = STATUS_CYCLE[index % len(STATUS_CYCLE)]
        entry["status"] = status
        entry["state"] = status if status in ("listening", "silent") else "unknown"
        listeners = []
        if status == "listening":
            kind = LISTENER_KINDS[listening % 4]
            owners = [] if kind == "system" else [
                {"pid": LISTENER_PID_BASE + listening, "name": OWNER_NAMES[(listening + 2) % len(OWNER_NAMES)]}]
            listeners = [{"id": str(LISTENER_PID_BASE + 500 + listening), "port": entry["port"],
                          "bind": entry["bind"], "kind": kind, "owners": owners}]
            listening += 1
        registered[f"{entry['port']}/{entry['bind']}"] = {"status": status, "listeners": listeners}
    return registered


def seed_scale_case(troll, case: str) -> dict:
    """Seed `case` into the running fixture through the CLI and return its expectations."""
    layout = LAYOUTS[case]
    seeder = _Seeder(troll, layout)
    seeder.apps()
    seeder.legacy()
    seeder.services()
    seeder.leases()
    seeder.stacks()
    zones = seeder.zones()
    seeder.unclaimed()
    entries = seeder.entries
    registered = _assign_listener_states(entries)
    keys = [entry["key"] for entry in entries]
    if len(set(keys)) != len(keys):
        raise RuntimeError("scale fixture produced duplicate entry keys")

    def count(section):
        return sum(entry["section"] == section for entry in entries)

    def keys_where(test):
        return [entry["key"] for entry in entries if test(entry)]

    stack_sizes = {}
    for entry in entries:
        if entry["stack"]:
            stack_sizes[entry["stack"]] = entry["stack_size"]
    conflicted = {key for zone in zones.values() for key in zone["conflicts"]}
    overlap = sorted(
        entry["port"] for entry in entries if entry["tier"] != "unregistered" and
        sum(entry["key"] in zone["conflicts"] for zone in zones.values()) > 1)
    expiring = keys_where(lambda e: e["expires_in"] is not None and e["expires_in"] < EXPIRING_SECONDS)
    return {
        "case": case,
        "sections": {
            "apps": {"groups": len(layout.app_components), "entries": count("apps")},
            "services_and_singles": {
                "entries": count("services_and_singles"),
                "legacy": sum(e["kind"] == "legacy" for e in entries),
                "services": sum(e["kind"] == "service" for e in entries),
            },
            "leases": {
                "entries": count("leases"), "standalone": sum(e["kind"] == "lease" for e in entries),
                "stacks": len(stack_sizes), "stack_entries": sum(stack_sizes.values()),
            },
            "unclaimed": {"entries": count("unclaimed")},
            "zones": {"entries": len(zones)},
        },
        "port_entries": len(entries),
        "entries": {entry["key"]: entry for entry in entries},
        "named": {
            "hostile": keys_where(lambda e: e["text_kind"] == "hostile"),
            "bidirectional": keys_where(lambda e: e["text_kind"] == "bidirectional"),
            "long": keys_where(lambda e: e["text_kind"] == "long"),
            "unknown_status": keys_where(lambda e: e["tier"] != "unregistered" and e["state"] == "unknown"),
            "listening": keys_where(lambda e: e["state"] == "listening" and e["tier"] != "unregistered"),
            "shared_services": keys_where(lambda e: bool(e["used_by"])),
            "one_member_stacks": keys_where(lambda e: e["stack_size"] == 1),
            "multi_member_stacks": keys_where(lambda e: (e["stack_size"] or 0) > 1),
            "expiring_leases": expiring,
            "overlapping_zone_ports": overlap,
        },
        "zones": zones,
        "drift": {
            "listening_unclaimed": count("unclaimed"),
            "claimed_silent": sum(v["status"] == "silent" for v in registered.values()),
            "leases_expiring": len(expiring),
            "zone_conflicts": len(conflicted),  # distinct allocations, as the summary counts them
        },
        "listener_view": {
            "registered": registered,
            "unclaimed": [
                {"id": e["id"], "port": e["port"], "bind": e["bind"], "kind": e["listener_kind"],
                 "owners": e["owners"]} for e in entries if e["tier"] == "unregistered"],
        },
    }


@contextmanager
def running_scale_troll(case: str):
    """Yield `(fixture, expected)`: a running service with `case` seeded into its registry."""
    with running_troll() as troll:
        yield troll, seed_scale_case(troll, case)


def overlay_ports(data: dict, view: dict) -> dict:
    """Return a copy of a `/dashboard/api/v1/ports` reply with the controlled listener view applied."""
    data = json.loads(json.dumps(data))
    for tier in ("apps", "services", "leases"):
        for row in data[tier]:
            controlled = view["registered"][f"{row['port']}/{row['bind']}"]
            row.pop("status", None)
            if controlled["status"] is not None:
                row["status"] = controlled["status"]
            row["listeners"] = controlled["listeners"]
    data["unregistered"] = view["unclaimed"]
    return data


def overlay_drift(data: dict, ports: dict, view: dict) -> dict:
    """Return a copy of a `/dashboard/api/v1/drift` reply consistent with the overlaid `ports` reply."""
    data = json.loads(json.dumps(data))
    silent = []
    for tier, rows in (("permanent", ports["apps"] + ports["services"]), ("lease", ports["leases"])):
        for row in rows:
            if row.get("status") == "silent":
                silent.append({"tier": tier, **{k: v for k, v in row.items()
                                                if k not in ("status", "listeners", "state", "group_tag")}})
    data["listening_unclaimed"] = view["unclaimed"]
    data["claimed_silent"] = silent
    data["counts"]["listening_unclaimed"] = len(view["unclaimed"])
    data["counts"]["claimed_silent"] = len(silent)
    return data


async def apply_listener_view(page, troll, expected: dict) -> None:
    """Apply the controlled listener view to the page's atomic registry snapshot."""
    view = expected["listener_view"]

    async def fail(route, message):
        await route.fulfill(status=500, json={"schema": 1, "error": {"message": message}})

    async def ports(route):
        try:
            data = overlay_ports(await (await route.fetch()).json(), view)
        except KeyError as missing:
            return await fail(route, f"scale fixture does not know registry row {missing}")
        await route.fulfill(json=data)

    async def snapshot(route):
        try:
            data = await (await route.fetch()).json()
            data["ports"] = overlay_ports(data["ports"], view)
            data["drift"] = overlay_drift(data["drift"], data["ports"], view)
        except KeyError as missing:
            return await fail(route, f"scale fixture does not know registry row {missing}")
        await route.fulfill(json=data)

    await page.route(troll.origin + PORTS, ports)
    await page.route(troll.origin + SNAPSHOT, snapshot)


async def open_scale_console(page, troll, expected: dict, *, pause: bool = True) -> None:
    """Serve the controlled listener view, load the console and wait for the first render.

    With `pause` the polling loop is stopped, so a measurement or a count never
    races a re-render.
    """
    await apply_listener_view(page, troll, expected)
    reply = await page.goto(troll.origin + "/?screen=console")
    if reply.status != 200:
        raise RuntimeError(f"console returned status {reply.status}")
    await page.locator("#loading-status").wait_for(state="hidden")
    await page.locator("#claim-port").wait_for(state="visible")
    if pause:
        await page.get_by_role("button", name="Pause refresh").click()


# Density measurement. The viewport and the area are fixed so that numbers from
# one layout and from another are comparable. An entry is an `article.entry`;
# Cards and List are two layouts of the same nodes (one class on `#registry-rows`),
# and the measurement runs on whichever layout the page is showing.
DENSITY_VIEWPORT = {"width": 1280, "height": 900}
DENSITY_AREA_PX = 600
ENTRY = ".entry"
ENTRY_LAYOUT = {  # section key -> (section element, entry selector)
    "apps": ("#apps", ENTRY),
    "services_and_singles": ("#single-claims", ENTRY),
    "leases": ("#leases", ENTRY),
    "unclaimed": ("#unregistered", ENTRY),
    "zones": ("#zones", ENTRY),
}

_DENSITY_SCRIPT = """({section, rows, area}) => {
  const root = document.querySelector(section);
  const nodes = [...root.querySelectorAll(rows)];
  const top = root.getBoundingClientRect().top + window.scrollY;
  const heights = nodes.map(node => node.getBoundingClientRect().height);
  const sorted = [...heights].sort((a, b) => a - b);
  // Entries that share a top edge sit side by side in a Cards grid: they form
  // one visual row, as high as its tallest entry. In List every row has one entry.
  const lines = [];
  nodes.forEach((node, index) => {
    const edge = node.getBoundingClientRect().top;
    const last = lines.at(-1);
    if (last && Math.abs(edge - last.edge) < 1) {
      last.count += 1;
      last.height = Math.max(last.height, heights[index]);
    } else {
      lines.push({ edge, count: 1, height: heights[index] });
    }
  });
  let used = 0, stacked = 0;
  for (const line of lines) {
    if (used + line.height > area) break;
    used += line.height;
    stacked += line.count;
  }
  const lead = nodes[0]?.querySelector(".entry-name") ?? root;
  const style = getComputedStyle(lead);
  const line = Number.parseFloat(style.lineHeight) || Number.parseFloat(style.fontSize) * 1.2;
  const median = sorted.length ? sorted[Math.floor(sorted.length / 2)] : 0;
  const widest = Math.max(0, ...lines.map(line => line.count));
  return {
    entries: nodes.length,
    fit_from_section_top: nodes.filter(node =>
      node.getBoundingClientRect().bottom + window.scrollY <= top + area).length,
    fit_rows_only: stacked,
    max_entries_per_row: widest,
    fit_at_median_height: widest > 1 ? null : median ? Math.floor(area / median) : 0,
    row_height_min: sorted[0] ?? 0, row_height_median: median, row_height_max: sorted.at(-1) ?? 0,
    line_height: line, median_row_lines: line ? Math.round(median / line * 10) / 10 : 0,
    section_height: root.getBoundingClientRect().height,
  };
}"""


async def measure_density(page, section: str, rows: str, area: int = DENSITY_AREA_PX) -> dict:
    """Count the entries that fit fully in `area` CSS pixels of one section.

    `fit_from_section_top` counts the entries whose bottom edge is within
    `area` pixels below the top of the section element, so headings and group
    headers use their real share of the area.
    `fit_rows_only` stacks the heights of the visual rows the entries form
    (entries that share a top edge, as in the Cards grid, are one row as high
    as the tallest of them) and ignores everything between rows. Both start at
    the first entry in document order.
    `max_entries_per_row` is the largest number of entries in one visual row.
    `fit_at_median_height` divides the area by the median entry height, so a
    few tall entries (long text, many conflicts) do not decide the figure. It
    is reported only for a one-column layout (`max_entries_per_row` of 1 or
    0) and is `None` otherwise.
    """
    return await page.evaluate(_DENSITY_SCRIPT, {"section": section, "rows": rows, "area": area})


async def measure_entry_density(page) -> dict:
    return {name: await measure_density(page, *selectors) for name, selectors in ENTRY_LAYOUT.items()}


async def _baseline(layout: str = "Cards") -> dict:
    from playwright.async_api import async_playwright

    with running_scale_troll(DENSE) as (troll, expected):
        async with async_playwright() as playwright:
            browser = await playwright.chromium.launch()
            try:
                page = await browser.new_page(viewport=DENSITY_VIEWPORT)
                page.set_default_timeout(WAIT_SECONDS * 1_000)
                await open_scale_console(page, troll, expected)
                await page.get_by_role("button", name=layout, exact=True).click()
                root_font = await page.evaluate("getComputedStyle(document.documentElement).fontSize")
                return {
                    "viewport": DENSITY_VIEWPORT, "area_px": DENSITY_AREA_PX, "root_font_size": root_font,
                    "layout": layout,
                    "browser": browser.version, "case": expected["case"],
                    "port_entries": expected["port_entries"], "sections": await measure_entry_density(page),
                }
            finally:
                await browser.close()


if __name__ == "__main__":
    # An optional argument, Cards or List, selects the layout; Cards is the default.
    chosen = sys.argv[1] if len(sys.argv) > 1 else "Cards"
    if chosen not in ("Cards", "List"):
        sys.exit("usage: scale_fixture.py [Cards|List]")
    json.dump(asyncio.run(_baseline(chosen)), sys.stdout, indent=2)
    sys.stdout.write("\n")
