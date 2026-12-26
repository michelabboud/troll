"""Measure the effective colours of the served console in Chromium."""

import math
import re
import unittest
from dataclasses import dataclass

from playwright.async_api import expect

from fixture import CLAIM_PORT, CLAIM_PROJECT, CLAIM_SERVICE
from test_console import CLAIM_PATH, ConsoleTestCase, PORTS, SNAPSHOT, fulfill_snapshot, fail_read, listener_responses, mutations_from


DRIFT = "/dashboard/api/v1/drift"
ZONES = "/dashboard/api/v1/zones"
TEXT_MINIMUM = 4.5
NON_TEXT_MINIMUM = 3.0
THEMES = (
    ("slate", "dark"), ("graphite", "dark"), ("harbor", "dark"),
    ("daylight", "light"), ("meridian", "light"), ("parchment", "light"),
    ("system", "light"), ("system", "dark"),
)
SYSTEM_DEFAULTS = {"light": "daylight", "dark": "slate"}
UNRENDERED_PAIRS = (
    "Accent text on canvas (the skip link paints its own surface; other links are inside panels)",
)
INITIAL_TIME = "2026-01-01T00:01:00Z"
REFRESH_TIME = "2026-01-01T00:02:00Z"

# Use Chromium's CSS parser and sRGB canvas for colours such as color(srgb ...)
# from color-mix(). Opaque sRGB is read losslessly from the canvas hex string.
# Return uncomposited layers to Python, from the element outward. Fail if a
# measured surface needs a spatial sample (e.g. a gradient) or group blending.
READ_PAINT = r"""(node, {kind, pseudo, tokens}) => {
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = 1;
    const ctx = canvas.getContext('2d', {colorSpace: 'srgb', colorType: 'float16', willReadFrequently: true});
    function rgba(value) {
        if (!CSS.supports('color', value)) throw new Error(`Unsupported CSS colour: ${value}`);
        ctx.fillStyle = value;
        const hex = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(ctx.fillStyle);
        if (hex) return [...hex.slice(1).map(channel => parseInt(channel, 16) / 255), 1];
        ctx.clearRect(0, 0, 1, 1);
        ctx.fillRect(0, 0, 1, 1);
        return Array.from(ctx.getImageData(0, 0, 1, 1, {pixelFormat: 'rgba-float16'}).data);
    }

    function background(style) {
        if (style.backgroundImage !== 'none') {
            throw new Error(`No flat colour sample for ${style.backgroundImage}`);
        }
        return rgba(style.backgroundColor);
    }

    // Keep the element and its adjacent surface distinct even for opaque controls.
    const layers = [];
    let adjacentIsOpaque = false;
    for (let current = node; current; current = current.parentElement) {
        const style = getComputedStyle(current);
        if (style.opacity !== '1' || style.filter !== 'none' || style.mixBlendMode !== 'normal') {
            throw new Error(`Unsupported group compositing on ${current.tagName}`);
        }
        if (adjacentIsOpaque) continue;
        const layer = background(style);
        if (current instanceof HTMLDialogElement && current.open && layer[3] !== 1) {
            throw new Error('A translucent dialog needs a sample of the page behind its backdrop');
        }
        layers.push(layer);
        adjacentIsOpaque = current !== node && layer[3] === 1;
    }

    const style = getComputedStyle(node, pseudo);
    const root = getComputedStyle(document.documentElement);
    let ink, painted = true, under = layers, ground = layers;
    switch (kind) {
        case 'text':
            // The fill paints the glyphs; it computes to color when unset.
            ink = style.getPropertyValue('-webkit-text-fill-color');
            break;
        case 'dot':
            ink = style.backgroundColor;
            painted = style.content !== 'none' && style.content !== 'normal' &&
                parseFloat(style.width) > 0 && parseFloat(style.height) > 0;
            break;
        case 'outer edge':
        case 'inner edge':
            ink = style.borderLeftColor;
            painted = parseFloat(style.borderLeftWidth) > 0 &&
                !['none', 'hidden'].includes(style.borderLeftStyle);
            if (style.backgroundClip !== 'border-box') under = layers.slice(1);
            if (kind === 'outer edge') ground = layers.slice(1);
            break;
        case 'focus':
            ink = style.outlineColor;
            painted = node.matches(':focus-visible') && parseFloat(style.outlineWidth) > 0 &&
                !['none', 'hidden'].includes(style.outlineStyle);
            under = ground = parseFloat(style.outlineOffset) < 0 ? layers : layers.slice(1);
            break;
        default:
            throw new Error(`Unknown paint sample: ${kind}`);
    }
    return {ink: rgba(ink), under, ground, painted,
        expected: tokens.map(token => token && rgba(root.getPropertyValue('--' + token).trim()))};
}"""


# Chromium's getComputedStyle reports the host element for meter
# pseudo-elements, so read the fill and track tokens from the shipped rules and
# resolve them on the root, as the page paints them.
READ_METER = r"""(node, warm) => {
    const fill = warm ? '.lease-meter.warm::-webkit-meter-optimum-value' : '.lease-meter::-webkit-meter-optimum-value';
    const rules = [...document.styleSheets].flatMap(sheet => [...sheet.cssRules]);
    const token = selector => {
        const rule = rules.find(rule => rule.selectorText === selector);
        const match = /^var\(--([a-z-]+)\)$/.exec(rule?.style.getPropertyValue('background') ?? '');
        if (!match) throw new Error(`No token background for ${selector}`);
        return match[1];
    };
    const tokens = [token(fill), token('.lease-meter::-webkit-meter-bar')];
    const root = getComputedStyle(document.documentElement);
    const canvas = document.createElement('canvas').getContext('2d');
    return {tokens, warm: node.classList.contains('warm'), colours: tokens.map(name => {
        canvas.fillStyle = root.getPropertyValue('--' + name).trim();
        return [1, 3, 5].map(index => parseInt(canvas.fillStyle.slice(index, index + 2), 16) / 255);
    })};
}"""


def composite(ink, ground):
    """Return the sRGB colour of an RGBA layer over an opaque RGB ground."""
    alpha = ink[3]
    return tuple(ink_channel * alpha + ground_channel * (1 - alpha)
                 for ink_channel, ground_channel in zip(ink[:3], ground))


def effective_background(layers):
    """Composite from the deepest visible opaque layer towards the viewer."""
    for index, layer in enumerate(layers):
        if layer[3] == 1:
            ground = tuple(layer[:3])
            for nearer in reversed(layers[:index]):
                ground = composite(nearer, ground)
            return ground
    raise ValueError("no opaque background under the sample")


def luminance(rgb):
    # WCAG 2.x relative luminance uses linearized sRGB, after compositing.
    linear = (c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in rgb)
    return sum(c * weight for c, weight in zip(linear, (0.2126, 0.7152, 0.0722)))


def contrast(first, second):
    dark, light = sorted((luminance(first), luminance(second)))
    return (light + 0.05) / (dark + 0.05)


@dataclass(frozen=True)
class Result:
    palette: str
    pair: str
    ratio: float
    minimum: float

    @property
    def passed(self):
        return self.ratio >= self.minimum

    def row(self):
        result = "PASS" if self.passed else "FAIL"
        return f"{self.palette:<13} | {self.pair:<51} | {self.ratio:6.2f} | {self.minimum:9.1f} | {result}"


class Measurements:
    def __init__(self, palette):
        self.palette = palette
        self.rows = []
        self.colours = []
        self.failures = []

    async def take(self, pair, node, kind="text", *, ink=None, ground=None, pseudo=None):
        await expect(node).to_be_visible()
        paint = await node.evaluate(READ_PAINT, {"kind": kind, "tokens": [ink, ground], "pseudo": pseudo})
        background = effective_background(paint["ground"])
        foreground = background
        if paint["painted"]:
            foreground = composite(paint["ink"], effective_background(paint["under"]))
        else:
            self.failures.append(f"{pair}: {kind} was not painted in the requested state")
        minimum = TEXT_MINIMUM if kind == "text" else NON_TEXT_MINIMUM
        result = Result(self.palette, pair, contrast(foreground, background), minimum)
        self.rows.append(result)
        self.colours.append((pair, foreground, background))
        if not result.passed:
            self.failures.append(result.row())
        expected_ink, expected_ground = paint["expected"]
        if ink and not same_colour(paint["ink"], expected_ink):
            self.failures.append(f"{pair}: ink {paint['ink']} differs from --{ink} {expected_ink}")
        if ground and not same_colour(background, expected_ground[:3]):
            self.failures.append(f"{pair}: ground {background} differs from --{ground} {expected_ground}")
        return result

    async def take_meter(self, pair, node, *, warm, ink):
        await expect(node).to_be_visible()
        paint = await node.evaluate(READ_METER, warm)
        if paint["warm"] != warm:
            self.failures.append(f"{pair}: meter warm state is {paint['warm']}")
        if paint["tokens"] != [ink, "band"]:
            self.failures.append(f"{pair}: meter paints --{paint['tokens'][0]} on --{paint['tokens'][1]}")
        foreground, background = paint["colours"]
        result = Result(self.palette, pair, contrast(foreground, background), NON_TEXT_MINIMUM)
        self.rows.append(result)
        self.colours.append((pair, tuple(foreground), tuple(background)))
        if not result.passed:
            self.failures.append(result.row())
        return result


def same_colour(first, second):
    # The floating-point canvas fallback can introduce half-float rounding.
    return all(math.isclose(a, b, abs_tol=0.0005) for a, b in zip(first, second, strict=True))


async def keyboard_focus(page, node, *, last=False):
    # Leave and return via Tab to put Chromium in keyboard focus mode even
    # after the preceding pointer action. The last dialog button has no successor.
    await node.focus()
    keys = ("Shift+Tab", "Tab") if last else ("Tab", "Shift+Tab")
    for key in keys:
        await page.keyboard.press(key)
    await expect(node).to_be_focused()


def palette_responses(claim, *, positive=False):
    responses = listener_responses()
    ports, drift, zones = (responses[path] for path in (PORTS, DRIFT, ZONES))
    component = dict(ports["apps"][0], component="frontend", web={"scheme": "http", "path": "/"})
    silent_claim = dict(claim, status="silent", listeners=[])
    ports["apps"] = [component, silent_claim]
    expires_at = "2026-01-01T01:00:00Z" if positive else "2026-01-02T00:00:00Z"
    lease = dict(ports["leases"][0], expires_at=expires_at)
    # A second lease expires under five minutes after both render times: its meter is warm.
    warm = dict(ports["leases"][1], status="silent", leased_at="2026-01-01T00:00:00Z",
                expires_at="2026-01-01T00:05:30Z")
    ports["leases"] = [lease, warm]
    drift["complete"] = False
    drift["skipped_rows"] = 1
    drift["claimed_silent"] = [dict(silent_claim, tier="permanent")]
    drift["counts"]["claimed_silent"] = 1
    if positive:
        label = "palette-fixture"
        conflict = dict(label=label, tier="permanent", port=component["port"], project=component["project"])
        zones["zones"] = [dict(label=label, enabled=True, ports=[str(component["port"])])]
        zones["conflicts"] = [conflict]
        drift["leases_expiring"] = [lease]
        drift["zone_conflicts"] = [conflict]
        drift["counts"].update(leases_expiring=1, zone_conflicts=1)
    return responses


class PaletteTests(ConsoleTestCase):
    def seeded_claim(self):
        status, port = self.http(f"{PORTS}/{CLAIM_PORT}")
        self.assertEqual(status, 200)
        claim, = port["permanent"]
        self.assertEqual(claim["service"], CLAIM_SERVICE)
        return claim

    async def route_reads(self, page, responses):
        async def respond(route):
            if route.request.method != "GET":
                await route.abort()
                return
            path = route.request.url.removeprefix(self.troll.origin)
            if path == SNAPSHOT:
                if any(value is None for value in responses.values()):
                    await fail_read(route)
                else:
                    await fulfill_snapshot(route, responses)
            elif path not in responses:
                await route.continue_()
            elif responses[path] is None:
                await fail_read(route)
            else:
                await route.fulfill(json=responses[path])

        await page.route(f"{self.troll.origin}/dashboard/api/v1/**", respond)

    async def test_shipped_palettes(self):
        claim = self.seeded_claim()
        measured = {}
        try:
            for choice, scheme in THEMES:
                palette = f"System {scheme}" if choice == "system" else choice.capitalize()
                checks = measured[palette] = Measurements(palette)
                with self.subTest(palette=palette):
                    await self.check_palette(claim, choice, scheme, checks)
                    if checks.failures:
                        self.fail("\n".join(checks.failures))
                    if choice == "system":
                        named = measured[SYSTEM_DEFAULTS[scheme].capitalize()]
                        self.assertEqual(checks.colours, named.colours)
        finally:
            print(f"\n{'Palette':<13} | {'Pair':<51} | {'Ratio':>6} | {'Threshold':>9} | Pass")
            for checks in measured.values():
                for result in checks.rows:
                    print(result.row())
            for pair in UNRENDERED_PAIRS:
                print(f"No shipped element: {pair}")

    async def check_palette(self, claim, choice, scheme, checks):
        responses = palette_responses(claim)
        async with self.console_page() as page:
            writes = mutations_from(page)
            await self.route_reads(page, responses)
            await page.clock.set_fixed_time(INITIAL_TIME)
            # Named themes must win even under the opposing OS preference.
            await page.emulate_media(color_scheme="light" if scheme == "dark" else "dark")
            await self.load_console(page)
            await page.get_by_role("button", name="Pause refresh").click()
            picker = page.get_by_label("Theme", exact=True)
            if choice == "system":
                await picker.select_option(SYSTEM_DEFAULTS[scheme])
                await picker.select_option("system")
                await page.emulate_media(color_scheme=scheme)
                self.assertIsNone(await page.locator("html").get_attribute("data-theme"))
            else:
                await picker.select_option(choice)
                await expect(page.locator("html")).to_have_attribute("data-theme", choice)
            await expect(picker).to_have_value(choice)
            await expect(page.locator("html")).to_have_css("color-scheme", scheme)

            await self.check_page_controls(page, picker, checks)
            await self.check_counts(page, checks, positive=False)
            await self.check_calm_lease_note(page, claim, responses, checks)
            responses.update(palette_responses(claim, positive=True))
            await page.clock.set_fixed_time(REFRESH_TIME)
            async with page.expect_request(f"{self.troll.origin}{SNAPSHOT}") as read:
                await page.get_by_role("button", name="Refresh now").click()
            self.assertEqual((await read.value).method, "GET")
            await expect(page.locator("#last-refresh")).to_have_attribute("datetime", "2026-01-01T00:02:00.000Z")
            await expect(page.get_by_role("button", name="Resume refresh")).to_be_visible()
            await self.check_counts(page, checks, positive=True)
            await self.check_matched_row(page, checks)
            await self.check_apps_screen(page, checks)
            await self.check_dialogs(page, checks)
            await self.check_success_banner(page, claim, checks)

            responses.update(palette_responses(claim))
            await page.get_by_role("button", name="Refresh now").click()
            await page.mouse.move(0, 0)
            for key, label in (("leases_expiring", "Expiry"), ("zone_conflicts", "Conflict")):
                count = page.locator(f'[data-drift="{key}"] [data-count]')
                await expect(count).to_have_text("0")
                await checks.take(f"{label} count returned to neutral", count, ink="text", ground="surface")

            ports_snapshot = responses[PORTS]
            responses[PORTS] = None
            await self.check_error_feedback(page, checks)
            responses[PORTS] = ports_snapshot
            await self.check_read_only(page, checks)
            # The only write is the release answered by check_success_banner.
            self.assertEqual(writes, [("DELETE", CLAIM_PATH)])
            self.assertEqual(self.registered_services(), [CLAIM_SERVICE])

    async def check_page_controls(self, page, picker, checks):
        take = checks.take
        refresh = page.get_by_role("button", name="Refresh now")
        primary = page.get_by_role("button", name="Reserve app")
        listener = page.get_by_label("Listener", exact=True)
        await page.mouse.move(0, 0)
        await take("Page heading on canvas", page.locator("#screen-title"), ink="text", ground="canvas")
        await take("Listener label on canvas", page.locator('label[for="listener-filter"]'), ink="muted")
        search = page.get_by_label("Search", exact=True)
        await expect(search).to_have_value("")
        await take("Search label on canvas", page.locator('label[for="search-filter"]'), ink="muted")
        await take("Search text / field", search, ink="text", ground="surface")
        await take("Search placeholder / field", search, ink="muted", ground="surface", pseudo="::placeholder")
        await take("Search edge / canvas", search, "outer edge", ink="control")
        await take("Summary label / tile", page.locator(".stat-label").first, ink="muted", ground="surface")
        # The fixture's warm lease expires under five minutes after the render time.
        urgent = page.locator("#leases-urgent")
        await expect(urgent).to_have_class("stat-note urgent")
        await take("Lease urgency note / tile", urgent, ink="warning", ground="surface")
        await take("Masthead address on surface", page.locator("#listening-address"), ink="muted")
        await take("Theme picker text", picker, ink="text", ground="button")
        await take("Theme picker edge / masthead", picker, "outer edge")
        cards = page.get_by_role("button", name="Cards", exact=True)
        await expect(cards).to_have_attribute("aria-pressed", "true")
        await take("Pressed layout text / fill", cards, ink="accent-text", ground="accent-fill")
        await take("Pressed layout edge / canvas", cards, "outer edge", ink="accent-text")
        await cards.hover()
        await take("Pressed layout text / hover fill", cards, ink="accent-text", ground="accent-hover")
        await page.mouse.move(0, 0)
        await take("Listener picker edge / canvas", listener, "outer edge")
        await keyboard_focus(page, listener)
        await take("Listener picker focus / canvas", listener, "focus")
        await keyboard_focus(page, search)
        await take("Search focus / canvas", search, "focus")
        await take("Refresh text / resting fill", refresh, ground="button")
        await take("Refresh edge / resting fill", refresh, "inner edge")
        await refresh.hover()
        await take("Refresh text / hover fill", refresh, ground="soft")
        await take("Refresh edge / hover fill", refresh, "inner edge")
        await take("Primary text / resting fill", primary, ink="accent-text", ground="accent-fill")
        await take("Primary edge / resting fill", primary, "inner edge")
        await primary.hover()
        await take("Primary text / hover fill", primary, ink="accent-text", ground="accent-hover")
        await take("Hovered primary edge / canvas", primary, "outer edge", ink="accent-text")
        await take("Incomplete-scan warning", page.locator("#scan-warning"), ink="warning", ground="warning-bg")
        current = page.get_by_role("link", name="Console", exact=True)
        other = page.get_by_role("link", name="Apps and local ports", exact=True)
        await expect(current).to_have_attribute("aria-current", "page")
        await page.mouse.move(0, 0)
        await take("Current screen text / fill", current, ink="accent-text", ground="accent-fill")
        await take("Current screen edge / canvas", current, "outer edge", ink="accent-text")
        await current.hover()
        await take("Current screen text / hover fill", current, ink="accent-text", ground="accent-hover")
        await page.mouse.move(0, 0)
        await take("Screen link text / resting fill", other, ink="text", ground="button")
        await take("Screen link edge / canvas", other, "outer edge", ink="control")
        await keyboard_focus(page, other)
        await take("Screen link focus / canvas", other, "focus")

    async def check_calm_lease_note(self, page, claim, responses, checks):
        # The summary note's ordinary state: no lease expires within five minutes.
        calm = palette_responses(claim)
        calm[PORTS]["leases"] = calm[PORTS]["leases"][:1]
        responses.update(calm)
        async with page.expect_request(f"{self.troll.origin}{SNAPSHOT}"):
            await page.get_by_role("button", name="Refresh now").click()
        note = page.locator("#leases-urgent")
        await expect(note).to_have_text("No lease expires within five minutes")
        await expect(note).to_have_class("stat-note")
        await page.mouse.move(0, 0)
        await checks.take("Lease calm note / tile", note, ink="muted", ground="surface")

    async def check_counts(self, page, checks, *, positive):
        take = checks.take
        for key, label, active_ink in (
            ("leases_expiring", "Expiry", "warning"), ("zone_conflicts", "Conflict", "danger"),
        ):
            tile = page.locator(f'[data-drift="{key}"]')
            count = tile.locator("[data-count]")
            label_node = tile.locator(".metric-label")
            ink = active_ink if positive else "text"
            state = "positive" if positive else "zero"
            await expect(count).to_have_text("1" if positive else "0")
            await page.mouse.move(0, 0)
            await expect(tile).to_have_attribute("aria-pressed", "false")
            await take(f"{label} {state} count / rest", count, ink=ink, ground="surface")
            await take(f"{label} {state} tile edge / ground", tile, "outer edge", ink="control")
            await tile.hover()
            await take(f"{label} {state} count / hover", count, ink=ink, ground="band")
            await take(f"{label} {state} label / hover", label_node, ink="muted", ground="band")
            await tile.click()
            await expect(tile).to_have_attribute("aria-pressed", "true")
            await take(f"{label} {state} count / pressed and hovered", count, ink=ink, ground="accent-soft")
            await page.mouse.move(0, 0)
            await take(f"{label} {state} count / pressed", count, ink=ink, ground="accent-soft")
            await take(f"{label} {state} label / pressed", label_node, ink="muted", ground="accent-soft")
            await take(f"{label} {state} pressed edge / ground", tile, "outer edge", ink="accent")
            await keyboard_focus(page, tile)
            await take(f"{label} {state} pressed focus / ground", tile, "focus")
            await tile.click()
            await expect(tile).to_have_attribute("aria-pressed", "false")

    async def check_matched_row(self, page, checks):
        take = checks.take
        component = page.locator("#app-groups .entry")
        claim_rows = page.locator("#single-claim-rows .entry")
        link = component.get_by_role("link", name=re.compile(r"^Open frontend on port"))
        live = component.get_by_text("Listening", exact=True)
        quiet = claim_rows.get_by_text("Silent", exact=True)
        await take("Listening pill", live, ink="live", ground="live-bg")
        await take("Listening status dot", live, "dot", ink="live", pseudo="::before")
        await take("Silent pill", quiet, ink="quiet", ground="quiet-bg")
        await take("Silent status dot", quiet, "dot", ink="quiet", pseudo="::before")
        await take("Conflict pill", component.get_by_text("Zone conflict", exact=True), ink="danger", ground="danger-bg")
        await take("Expiry pill", page.get_by_text("Expiring soon", exact=True), ink="warning", ground="warning-bg")
        await take("Claim bind on surface", claim_rows.locator(".bind"), ink="muted", ground="surface")
        await take("Claim text on surface", claim_rows.locator(".entry-name"), ink="text", ground="surface")
        await take("Port chip text", claim_rows.locator(".port"), ink="chip-ink", ground="chip-a")
        await take("Group summary on band", page.locator("#app-groups .group-title .small"), ink="muted", ground="band")
        await take("Group name on band", page.locator("#app-groups .group-title h4"), ink="text", ground="band")
        await take("Open link on surface", link, ink="accent", ground="surface")
        await take("Open link edge / surface", link, "outer edge", ink="control")
        await link.hover()
        await take("Open link text / hover fill", link, ink="accent", ground="soft")
        await page.mouse.move(0, 0)
        meters = page.locator("#lease-rows meter")
        await expect(meters).to_have_count(2)
        await checks.take_meter("Lease meter fill / track", meters.first, warm=False, ink="accent")
        await checks.take_meter("Warm lease meter fill / track", meters.last, warm=True, ink="warning")
        await take("Lease meter edge / surface", meters.first, "outer edge", ink="control", ground="surface")

        header = page.locator("#app-groups .group-head")
        add_components = header.get_by_role("button", name=re.compile(r"^Add components to"))
        await take("Group header action edge / band", add_components, "outer edge")
        await keyboard_focus(page, add_components)
        await take("Group header action focus / band", add_components, "focus")

        listener = page.get_by_label("Listener", exact=True)
        await listener.select_option("listening")
        await expect(claim_rows).to_have_count(0)
        await expect(component.get_by_text("Matches filter", exact=True)).to_be_visible()
        await take("Matched row text", component.locator(".entry-name"), ink="text", ground="accent-soft")
        await take("Matched row bind", component.locator(".bind"), ink="muted", ground="accent-soft")
        await take("Open link in matched row", link, ink="accent", ground="accent-soft")
        await take("Open link edge / matched row", link, "outer edge", ink="control", ground="accent-soft")
        edit = component.get_by_role("button", name=re.compile(r"^Edit "))
        await take("Matched row action edge / row", edit, "outer edge", ink="control")
        await keyboard_focus(page, edit)
        await take("Matched row action focus / row", edit, "focus")

        # List hides entry action words until hover or keyboard focus shows them.
        await page.get_by_role("button", name="List", exact=True).click()
        label = edit.locator(".action-label")
        await page.mouse.move(0, 0)
        await page.locator("#screen-title").click()
        await expect(label).to_be_hidden()
        await keyboard_focus(page, edit)
        await expect(label).to_have_text("Edit")
        await take("List action label / tooltip", label, ink="text", ground="surface")
        await take("List action label edge / tooltip", label, "inner edge", ink="control", ground="surface")
        await take("List matched row text", component.locator(".entry-name"), ink="text", ground="accent-soft")
        await page.get_by_role("button", name="Cards", exact=True).click()
        await listener.select_option("silent")
        await expect(component).to_have_count(0)
        await expect(claim_rows.locator(".port")).to_have_text(str(CLAIM_PORT))
        await listener.select_option("all")
        await expect(component).to_have_count(1)

    async def check_apps_screen(self, page, checks):
        take = checks.take
        show = page.locator("#app-groups .group-head").get_by_role("link", name=re.compile(r"^Show in Apps: "))
        await page.mouse.move(0, 0)
        await take("Show in Apps text / resting fill", show, ink="text", ground="button")
        await take("Show in Apps edge / band", show, "outer edge", ink="control")
        await keyboard_focus(page, show)
        await take("Show in Apps focus / band", show, "focus")
        await show.click()
        await expect(page.locator("#screen-title")).to_have_text("Apps and local ports")
        group = page.locator("#project-rows section.project").filter(has=page.locator(".entry")).first
        head = group.locator(":scope > .group-head")
        await page.mouse.move(0, 0)
        await take("Project name on band", head.locator("h3"), ink="text", ground="band")
        await take("Project summary on band", head.locator(".small"), ink="muted", ground="band")
        await take("Project mark text", head.locator(".project-mark"), ink="chip-ink", ground="chip-a")
        await take("Project part heading on band", group.locator(".project-part > h4").first, ink="muted", ground="band")
        current = page.get_by_role("link", name="Apps and local ports", exact=True)
        await take("Current Apps screen text / fill", current, ink="accent-text", ground="accent-fill")
        await page.get_by_role("link", name="Console", exact=True).click()
        await expect(page.locator("#screen-title")).to_have_text("Port registry")

    async def check_dialogs(self, page, checks):
        take = checks.take
        await page.get_by_role("button", name="Reserve app").click()
        dialog = page.get_by_role("dialog", name="Reserve app")
        hint = dialog.get_by_text(re.compile(r"^Use a name, optional :service role"))
        await expect(hint).to_have_css("font-weight", "400")
        await take("Component-list hint on dialog surface", hint, ink="muted", ground="surface")
        await dialog.get_by_role("button", name="Cancel").click()

        await page.locator("#claim-port").click()
        dialog = page.get_by_role("dialog", name="Claim port")
        field = dialog.locator("#field-port")
        hint = dialog.locator("#field-port-hint")
        await expect(field).to_have_accessible_description("Use a port from 1 through 65535.")
        await expect(hint).to_have_css("font-weight", "400")
        await take("Field hint on dialog surface", hint, ink="muted", ground="surface")
        await field.fill(str(CLAIM_PORT))
        await take("Input text on surface", field, ink="text", ground="surface")
        await take("Input edge / dialog surface", field, "outer edge")
        await keyboard_focus(page, field)
        await take("Input focus / dialog surface", field, "focus")
        primary = dialog.get_by_role("button", name="Claim port")
        await primary.hover()
        await take("Dialog primary text / hover fill", primary, ink="accent-text", ground="accent-hover")
        await take("Hovered dialog primary edge / surface", primary, "outer edge", ink="accent-text")
        await dialog.get_by_role("button", name="Cancel").click()
        await expect(dialog).to_be_hidden()

        await page.get_by_role("button", name=f"Edit {CLAIM_PROJECT} on port {CLAIM_PORT}").click()
        dialog = page.get_by_role("dialog", name=re.compile(r"^Edit claim on port"))
        field = dialog.locator("#field-port")
        await expect(field).to_have_js_property("readOnly", True)
        await take("Read-only input text / fill", field, ink="text", ground="soft")
        await take("Read-only input edge / fill", field, "inner edge")
        await take("Edit description on surface", dialog.locator("#dialog-description"), ink="muted", ground="surface")
        await dialog.get_by_role("button", name="Cancel").click()

        opener = page.get_by_role("button", name=f"Release {CLAIM_PROJECT} on port {CLAIM_PORT}")
        await take("Release opener text / resting fill", opener, ink="danger", ground="button")
        await opener.hover()
        await take("Release opener text / hover fill", opener, ink="danger", ground="danger-bg")
        await take("Release opener edge / hover fill", opener, "inner edge")
        dialog = await self.open_release(page)
        await expect(page.locator("dialog:modal")).to_be_visible()
        scope = dialog.locator("#dialog-scope > p")
        await expect(scope).to_contain_text("Anything listening on this port keeps running.")
        await take("Release scope text on dialog surface", scope, ink="text", ground="surface")
        confirm = dialog.get_by_role("button", name="Confirm removal")
        await expect(confirm).to_be_enabled()
        await page.mouse.move(0, 0)
        await take("Release confirmation text / resting fill", confirm, ink="dFillInk", ground="dFill")
        await take("Release confirmation edge / dialog surface", confirm, "outer edge")
        await confirm.hover()
        await expect(confirm).to_have_css("text-decoration-line", "underline")
        await take("Release confirmation text / hover fill", confirm, ink="dFillInk", ground="dFill")
        await page.mouse.move(0, 0)
        await keyboard_focus(page, confirm, last=True)
        await take("Release confirmation text / keyboard focus", confirm, ink="dFillInk", ground="dFill")
        await take("Release confirmation focus / dialog surface", confirm, "focus")
        await dialog.get_by_role("button", name="Cancel").click()
        await expect(dialog).to_be_hidden()

    async def check_success_banner(self, page, claim, checks):
        # Answer the release with the entry the service returns, so the registry
        # stays untouched and the page renders its success banner.
        async def release(route):
            await route.fulfill(json=claim)

        await page.route(self.troll.origin + CLAIM_PATH, release)
        dialog = await self.open_release(page)
        await dialog.get_by_role("button", name="Confirm removal").click()
        await expect(dialog).to_be_hidden()
        banner = page.locator("#action-result")
        await expect(banner).to_contain_text("Claim released.")
        await expect(banner).to_have_class("banner success")
        await page.mouse.move(0, 0)
        await checks.take("Success banner indicator", banner, "inner edge", ink="live", ground="surface")
        await page.unroute(self.troll.origin + CLAIM_PATH, release)

    async def check_error_feedback(self, page, checks):
        take = checks.take
        await page.get_by_role("button", name="Refresh now").click()
        banner = page.locator("#fetch-error")
        message = banner.get_by_role("alert")
        await expect(message).to_contain_text("Showing stale data")
        await take("Read error banner text", message, ink="danger", ground="danger-bg")
        retry = banner.get_by_role("button", name="Retry", exact=True)
        await expect(retry).to_be_enabled()
        await take("Retry edge / error banner", retry, "outer edge")
        await keyboard_focus(page, retry)
        await take("Retry focus / error banner", retry, "focus")
        # A failed stale-action read displays the shared action feedback banner.
        await page.locator("#claim-port").click()
        feedback = page.locator("#action-result")
        await expect(feedback).to_contain_text("Could not open this action")
        await expect(feedback).to_have_class("banner error")
        await take("Action error banner text", feedback, ink="danger", ground="danger-bg")

    async def check_read_only(self, page, checks):
        # The served page has a read-only state when the meta token is empty.
        # Exercise it on reload without provoking a write or changing its CSP.
        async def remove_token(route):
            response = await route.fetch()
            html, count = re.subn(r'(<meta name="troll-token" content=")[^"]*', r'\1', await response.text())
            self.assertEqual(count, 1, "expected one console token meta element")
            await route.fulfill(response=response, body=html)

        await page.route(f"{self.troll.origin}/?screen=console", remove_token)
        await page.reload()
        # Dashboard reads require the page token too; losing it cannot report
        # a successful refresh. The access warning remains keyboard operable.
        await expect(page.locator("#last-refresh")).to_have_text("Never")
        self.assertIsNone(await page.locator("#last-refresh").get_attribute("datetime"))
        banner = page.locator("#access-warning")
        reload_button = banner.get_by_role("button", name="Reload", exact=True)
        await expect(reload_button).to_be_enabled()
        await checks.take("Reload edge / access warning", reload_button, "outer edge", ground="warning-bg")
        await keyboard_focus(page, reload_button)
        await checks.take("Reload focus / access warning", reload_button, "focus", ground="warning-bg")
        primary = page.get_by_role("button", name="Reserve app")
        await expect(primary).to_be_disabled()
        await checks.take("Disabled button text / fill", primary, ink="muted", ground="soft")

    async def test_pressed_filter_label_is_underlined_in_forced_colours(self):
        async with self.console_page() as page:
            await page.emulate_media(forced_colors="active")
            await self.load_console(page)
            filter_button = page.locator('[data-drift="listening_unclaimed"]')
            label = filter_button.locator(".metric-label")
            await expect(filter_button).to_have_attribute("aria-pressed", "false")
            await expect(label).to_have_css("text-decoration-line", "none")

            await filter_button.click()
            await page.mouse.move(0, 0)
            await expect(filter_button).to_have_attribute("aria-pressed", "true")
            await expect(label).to_have_css("text-decoration-line", "underline")

    async def test_wrong_component_token_fails_rendered_measurement(self):
        async with self.console_page() as page:
            await self.route_reads(page, palette_responses(self.seeded_claim()))
            await self.load_console(page)
            await page.get_by_label("Theme", exact=True).select_option("daylight")
            heading = page.locator("#screen-title")
            checks = Measurements("Daylight")
            before = await checks.take("Page heading on canvas", heading, ink="text", ground="canvas")
            self.assertEqual(checks.failures, [])
            # The embedded CSS and its palette definitions stay intact. Only
            # this component consumes the wrong token, through a translucent mix.
            await page.evaluate("""() => {
                const override = new CSSStyleSheet();
                override.replaceSync('#screen-title { color: color-mix(in srgb, var(--canvas) 80%, transparent); }');
                document.adoptedStyleSheets = [...document.adoptedStyleSheets, override];
            }""")
            after = await checks.take("Page heading with wrong canvas ink", heading, ground="canvas")
            print(f"\nWrong-token regression\n{before.row()}\n{after.row()}")
            self.assertFalse(after.passed, after.row())
            self.assertAlmostEqual(after.ratio, 1.0, delta=0.01)


class ContrastMathTests(unittest.TestCase):
    def test_wcag_reference_ratios(self):
        white, black = (1.0, 1.0, 1.0), (0.0, 0.0, 0.0)
        self.assertEqual(contrast(white, black), 21.0)
        self.assertEqual(contrast(black, black), 1.0)
        self.assertAlmostEqual(contrast(white, (0.5, 0.5, 0.5)), 3.976653, places=6)
        self.assertAlmostEqual(contrast(white, (1.0, 0.0, 0.0)), 3.998477, places=6)

    def test_unrounded_threshold(self):
        self.assertFalse(Result("fixture", "text", 4.49999, TEXT_MINIMUM).passed)
        self.assertTrue(Result("fixture", "text", 4.5, TEXT_MINIMUM).passed)
        self.assertFalse(Result("fixture", "edge", 2.99999, NON_TEXT_MINIMUM).passed)
        self.assertTrue(Result("fixture", "edge", 3.0, NON_TEXT_MINIMUM).passed)

    def test_alpha_layers(self):
        red_at_half = (1.0, 0.0, 0.0, 0.5)
        blue_at_half = (0.0, 0.0, 1.0, 0.5)
        white = (1.0, 1.0, 1.0, 1.0)
        layers = [(0.0, 1.0, 0.0, 0.0), red_at_half, blue_at_half, white, (0.0, 0.0, 0.0, 1.0)]
        ground = effective_background(layers)
        self.assertEqual(ground, (0.75, 0.25, 0.5))
        self.assertEqual(composite((0.0, 0.0, 0.0, 0.5), ground), (0.375, 0.125, 0.25))
        self.assertEqual(composite((0.0, 0.0, 0.0, 1.0), ground), (0.0, 0.0, 0.0))

    def test_unknown_background_does_not_assume_white(self):
        with self.assertRaisesRegex(ValueError, "no opaque background"):
            effective_background([(0.0, 0.0, 0.0, 0.25)])
