"""Batch E behaviour in Chromium against the console embedded in troll."""

import asyncio
import json
import re
import unittest
from contextlib import ExitStack, asynccontextmanager, closing
from http.client import HTTPConnection
from urllib.parse import urlsplit

from playwright.async_api import Route, async_playwright, expect

from fixture import (
    CLAIM_PORT,
    CLAIM_PROJECT,
    CLAIM_SERVICE,
    LOOPBACK,
    WAIT_SECONDS,
    running_troll,
)


PORTS = "/api/v1/ports"
CLAIMS = "/api/v1/claims"
CLAIM_PATH = f"{CLAIMS}/{CLAIM_PORT}"
POLL_INTERVAL_MS = 5_000
READ_FAILURE = "Fixture registry read failed."
OPEN_FAILURE = "Could not open this action: the registry could not be refreshed. Retry, then try again."
SUBMIT_FAILURE = "Could not read the current registry. Retry the read before submitting."
EXPECTED_CSP = (
    "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; "
    "img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
)


class PortReads:
    """Hold the next ports read at the browser boundary and count all attempts."""

    def __init__(self):
        self.count = 0
        self.next_read: asyncio.Future[Route] | None = None

    def hold_next(self) -> asyncio.Future[Route]:
        if self.next_read is not None:
            raise RuntimeError("a ports read is already armed")
        self.next_read = asyncio.get_running_loop().create_future()
        return self.next_read

    async def intercept(self, route: Route) -> None:
        self.count += 1
        read, self.next_read = self.next_read, None
        if read is None or read.cancelled():
            await route.continue_()
        else:
            read.set_result(route)


async def fail_read(route: Route, message: str = READ_FAILURE) -> None:
    await route.fulfill(status=503, json={"schema": 1, "error": {"message": message}})


def mutations_from(page):
    mutations = []

    def record(request):
        if request.method in {"POST", "PATCH", "DELETE", "PUT"}:
            mutations.append((request.method, urlsplit(request.url).path))

    page.on("request", record)
    return mutations


class ConsoleTestCase(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        resources = ExitStack()
        self.addCleanup(resources.close)
        self.troll = resources.enter_context(running_troll())

    async def asyncSetUp(self):
        playwright = await async_playwright().start()
        self.addAsyncCleanup(playwright.stop)
        self.browser = await playwright.chromium.launch()
        self.addAsyncCleanup(self.browser.close)

    @asynccontextmanager
    async def console_page(self):
        context = await self.browser.new_context()
        try:
            page = await context.new_page()
            page.set_default_timeout(WAIT_SECONDS * 1_000)
            yield page
        finally:
            await context.close()

    async def load_console(self, page):
        reply = await page.goto(self.troll.origin)
        self.assertEqual(reply.status, 200)
        await expect(page.locator("#claim-port")).to_be_enabled(timeout=WAIT_SECONDS * 1_000)
        return reply

    async def open_release(self, page):
        await page.get_by_role("button", name=f"Release {CLAIM_PROJECT} on port {CLAIM_PORT}").click()
        dialog = page.get_by_role("dialog")
        await expect(dialog).to_have_accessible_name(f"Release port {CLAIM_PORT} · {CLAIM_SERVICE}")
        return dialog

    def http(self, path, *, method="GET", headers=None, body=None):
        headers = dict(headers or {})
        if body is not None:
            headers["Content-Type"] = "application/json"
            body = json.dumps(body)
        with closing(HTTPConnection(LOOPBACK, self.troll.port, timeout=WAIT_SECONDS)) as connection:
            connection.request(method, path, body=body, headers=headers)
            response = connection.getresponse()
            return response.status, json.loads(response.read())

    def registered_services(self, port=CLAIM_PORT):
        status, check = self.http(f"{PORTS}/{port}")
        self.assertEqual(status, 200)
        return [entry["service"] for entry in check["permanent"]]


class LiveConsoleTests(ConsoleTestCase):
    async def test_live_page_guards_and_claim_release(self):
        status, problem = self.http("/", headers={"Host": "fixture.invalid"})
        self.assertEqual(status, 403)
        self.assertEqual(problem["error"]["message"], "Host is not allowed")

        token = self.troll.session_token()
        guard_port = CLAIM_PORT + 1
        claim = {"port": guard_port, "project": "guard-sample", "service": "Guard sample"}
        for label, headers, expected_status, message in (
            ("missing Origin", {"X-Troll-Token": token}, 403, "Origin is not allowed"),
            ("foreign Origin", {"Origin": "https://fixture.invalid", "X-Troll-Token": token},
             403, "Origin is not allowed"),
            ("missing token", {"Origin": self.troll.origin}, 401, "a valid X-Troll-Token is required"),
            ("invalid token", {"Origin": self.troll.origin, "X-Troll-Token": "invalid-fixture-token"},
             401, "a valid X-Troll-Token is required"),
        ):
            with self.subTest(guard=label):
                status, problem = self.http(CLAIMS, method="POST", headers=headers, body=claim)
                self.assertEqual(status, expected_status)
                self.assertEqual(problem["error"]["message"], message)
        self.assertEqual(self.registered_services(guard_port), [])

        async with self.console_page() as page:
            reply = await self.load_console(page)
            self.assertEqual(reply.headers.get("content-security-policy"), EXPECTED_CSP)
            self.assertEqual(reply.headers.get("cache-control"), "no-store")
            page_token = await page.locator('meta[name="troll-token"]').get_attribute("content")
            self.assertTrue(page_token == token, "page token differs from the fixture service token")

            writes = mutations_from(page)
            dialog = await self.open_release(page)
            await dialog.get_by_role("button", name="Cancel").click()
            await expect(dialog).to_be_hidden()
            self.assertEqual(writes, [])
            self.assertEqual(self.registered_services(), [CLAIM_SERVICE])

            dialog = await self.open_release(page)
            await dialog.get_by_role("button", name="Confirm removal").click()
            await expect(dialog).to_be_hidden()
            await expect(page.locator("#action-result")).to_contain_text("Claim released.")
            self.assertEqual(writes, [("DELETE", CLAIM_PATH)])
            self.assertEqual(self.registered_services(), [])


class RouteControlledConsoleTests(ConsoleTestCase):
    async def start_timed_console(self, page):
        reads = PortReads()
        await page.route(self.troll.origin + PORTS, reads.intercept)
        await page.clock.install(time="2026-01-01T00:00:00Z")
        await page.clock.pause_at("2026-01-01T01:00:00Z")
        await self.load_console(page)
        return reads

    async def test_stale_action_open_shares_pending_read_across_refresh_clicks(self):
        for click_count in (1, 3, 4, 12):
            for fail in (False, True):
                with self.subTest(refresh_clicks=click_count, read_fails=fail):
                    async with self.console_page() as page:
                        await self.check_stale_opener(page, click_count, fail)

    async def test_pause_during_action_open_leaves_joined_poll_pending(self):
        async with self.console_page() as page:
            await self.check_stale_opener(page, click_count=0, fail=False, pause=True)

    async def check_stale_opener(self, page, click_count, fail, *, pause=False):
        reads = await self.start_timed_console(page)
        writes = mutations_from(page)
        refresh = page.get_by_role("button", name="Refresh now")
        opener = page.locator("#claim-port")
        banner = page.locator("#fetch-error")
        result = page.locator("#action-result")
        dialog = page.get_by_role("dialog", name="Claim port")

        failed = reads.hold_next()
        await refresh.click()
        await fail_read(await asyncio.wait_for(failed, WAIT_SECONDS), "Fixture initial refresh failed.")
        await expect(banner).to_contain_text("Showing stale data")

        before_poll = reads.count
        pending = reads.hold_next()
        await page.clock.run_for(POLL_INTERVAL_MS)
        poll = await asyncio.wait_for(pending, WAIT_SECONDS)
        await opener.click()
        for _ in range(click_count):
            await refresh.click()
        if pause:
            await page.get_by_role("button", name="Pause refresh").click()
            await expect(page.get_by_role("button", name="Resume refresh")).to_be_visible()
        await expect(dialog).to_be_hidden()
        await expect(result).to_be_empty()
        self.assertEqual(reads.count, before_poll + 1)

        if fail:
            await fail_read(poll)
            await expect(result).to_have_text(OPEN_FAILURE)
            await expect(banner).to_contain_text(READ_FAILURE)
            await expect(dialog).to_be_hidden()
            self.assertEqual(reads.count, before_poll + 1)
            await banner.get_by_role("button", name="Retry", exact=True).click()
            await expect(banner).to_be_hidden()
            await expect(dialog).to_be_hidden()
            self.assertEqual(reads.count, before_poll + 2)
            await opener.click()
        else:
            await poll.continue_()
            await expect(banner).to_be_hidden()

        await expect(dialog).to_be_visible()
        await expect(result).to_be_empty()
        self.assertEqual(reads.count, before_poll + (2 if fail else 1))
        await dialog.get_by_role("button", name="Cancel").click()
        self.assertEqual(writes, [])

    async def hold_release_preflight(self, page):
        reads = await self.start_timed_console(page)
        dialog = await self.open_release(page)
        writes = mutations_from(page)
        last_refresh = page.locator("#last-refresh")

        previous = await last_refresh.get_attribute("datetime")
        before_poll = reads.count
        await page.clock.run_for(POLL_INTERVAL_MS)
        await expect(last_refresh).not_to_have_attribute("datetime", previous)
        self.assertEqual(reads.count, before_poll + 1)

        pending = reads.hold_next()
        await dialog.get_by_role("button", name="Confirm removal").click()
        preflight = await asyncio.wait_for(pending, WAIT_SECONDS)
        await expect(page.locator("#action-form")).to_have_attribute("aria-busy", "true")
        await expect(dialog.get_by_role("button", name="Confirm removal")).to_be_disabled()
        await expect(dialog.get_by_role("button", name="Cancel")).to_be_disabled()
        await expect(page.locator("#dialog-status")).to_be_empty()
        self.assertEqual(writes, [])

        await self.click_inert_masthead(page)
        previous = await last_refresh.get_attribute("datetime")
        await page.clock.run_for(POLL_INTERVAL_MS)
        await expect(last_refresh).to_have_attribute("datetime", previous)
        await expect(page.locator("#action-form")).to_have_attribute("aria-busy", "true")
        self.assertEqual(reads.count, before_poll + 2)
        self.assertEqual(writes, [])
        return dialog, preflight, writes

    async def click_inert_masthead(self, page):
        masthead = page.locator(".masthead")
        await page.evaluate("window.scrollTo(0, 0)")
        await masthead.evaluate("""header => {
            header.dataset.testClicks = "0";
            header.addEventListener("click", () => {
                header.dataset.testClicks = String(Number(header.dataset.testClicks) + 1);
            });
        }""")
        await expect(page.locator("dialog:modal")).to_be_visible()
        for control in (page.locator("#refresh-now"), page.locator("#refresh-toggle")):
            await expect(control).to_be_in_viewport()
            box = await control.bounding_box()
            self.assertIsNotNone(box)
            await page.mouse.click(box["x"] + box["width"] / 2, box["y"] + box["height"] / 2)
            await control.focus()
            await expect(control).not_to_be_focused()
        await expect(masthead).to_have_attribute("data-test-clicks", "0")
        await expect(page.locator("#refresh-toggle")).to_have_text("Pause refresh")

    async def test_held_submit_preflight_allows_one_live_write_after_success(self):
        async with self.console_page() as page:
            dialog, preflight, writes = await self.hold_release_preflight(page)
            await preflight.continue_()
            await expect(dialog).to_be_hidden()
            await expect(page.locator("#action-result")).to_contain_text("Claim released.")
            await expect(page.locator("#fetch-error")).to_be_hidden()
            self.assertEqual(writes, [("DELETE", CLAIM_PATH)])
            self.assertEqual(self.registered_services(), [])

    async def test_failed_submit_preflight_requires_retry_and_another_confirmation(self):
        async with self.console_page() as page:
            dialog, preflight, writes = await self.hold_release_preflight(page)
            await fail_read(preflight)
            status = page.locator("#dialog-status")
            submit = dialog.get_by_role("button", name="Confirm removal")
            retry = dialog.get_by_role("button", name="Retry read")
            await expect(status).to_have_text(SUBMIT_FAILURE)
            await expect(submit).to_be_disabled()
            await expect(retry).to_be_enabled()
            self.assertEqual(writes, [])

            await retry.click()
            await expect(status).to_have_text("Registry refreshed. Review the form before submitting.")
            await expect(retry).to_be_hidden()
            await expect(submit).to_be_enabled()
            await expect(page.locator("#fetch-error")).to_be_hidden()
            self.assertEqual(writes, [])
            self.assertEqual(self.registered_services(), [CLAIM_SERVICE])
            await dialog.get_by_role("button", name="Cancel").click()

    async def test_changed_scope_during_submit_preflight_requires_review_before_any_write(self):
        async with self.console_page() as page:
            dialog, preflight, writes = await self.hold_release_preflight(page)
            service = "Updated sample service"
            self.troll.cli("edit", str(CLAIM_PORT), "--service", service)
            await preflight.continue_()
            await expect(page.locator("#dialog-scope")).to_contain_text(service)
            status = page.locator("#dialog-status")
            await expect(status).to_have_text(
                "The details changed. Review the updated scope before submitting."
            )
            submit = dialog.get_by_role("button", name="Confirm removal")
            await expect(submit).to_be_disabled()
            self.assertEqual(writes, [])

            await dialog.get_by_role("button", name="Review updated details").click()
            await expect(status).to_have_text("Updated details reviewed. Confirm to submit.")
            await expect(submit).to_be_enabled()
            self.assertEqual(writes, [])
            self.assertEqual(self.registered_services(), [service])
            await dialog.get_by_role("button", name="Cancel").click()

    async def test_listener_states_and_unregistered_drift_join(self):
        async with self.console_page() as page:
            for path, payload in listener_responses().items():
                await page.route(self.troll.origin + path, fulfill_json(payload))
            await self.load_console(page)
            await page.get_by_role("button", name="Pause refresh").click()

            listener_filter = page.get_by_label("Listener", exact=True)
            registered = (
                ("#single-claim-rows tbody", 47010),
                ("#lease-rows tbody", 47110),
            )
            unregistered = page.locator("#unregistered-rows tbody tr")
            for state, label, offsets, observed in (
                ("listening", "Listening", [0], 3),
                ("silent", "Silent", [1], 0),
                ("unknown", "Listener unknown", [2, 3, 4, 5], 0),
            ):
                with self.subTest(listener=state):
                    await listener_filter.select_option(state)
                    for selector, base_port in registered:
                        rows = page.locator(selector)
                        ports = [str(base_port + offset) for offset in offsets]
                        await expect(rows.locator(".port")).to_have_text(ports)
                        await expect(rows.locator(".state")).to_have_text([label] * len(offsets))
                    await expect(unregistered).to_have_count(observed)

            await listener_filter.select_option("all")
            for selector, _ in registered:
                await expect(page.locator(f"{selector} tr")).to_have_count(6)
            await expect(unregistered).to_have_count(3)

            drift = page.get_by_role("button", name=re.compile(r"^Listening unclaimed"))
            await expect(drift.locator("[data-count]")).to_have_text("1")
            await drift.click()
            await expect(unregistered).to_have_count(1)
            await expect(unregistered).to_have_attribute("id", "unregistered-socket-100")
            await expect(unregistered.locator(".port")).to_have_text("47210")
            await expect(unregistered.locator(".bind")).to_have_text(LOOPBACK)

            await listener_filter.select_option("silent")
            await expect(unregistered).to_have_count(0)
            await listener_filter.select_option("all")
            await expect(drift).to_have_attribute("aria-pressed", "true")
            await expect(unregistered).to_have_count(1)


def fulfill_json(payload):
    async def respond(route):
        await route.fulfill(json=payload)

    return respond


def listener_responses():
    def socket(port, identity, bind=LOOPBACK):
        return {"id": identity, "port": port, "bind": bind, "kind": "ours", "owners": []}

    permanent, leases = [], []
    for offset, status in enumerate(("listening", "silent", "unknown", "future-status", None, ...)):
        status_field = {} if status is ... else {"status": status}
        permanent.append({
            "port": 47010 + offset, "bind": LOOPBACK, "project": f"sample-app-{offset}",
            "claimed_by": "fixture-user", "claimed": "2026-01-01", "role": "app",
            "service": f"Sample app {offset}", "tag": f"claim-{offset}", **status_field,
            "listeners": [socket(47010, "10")] if status == "listening" else [],
        })
        leases.append({
            "port": 47110 + offset, "bind": LOOPBACK, "project": f"sample-lease-{offset}",
            "holder": "fixture-user", "purpose": f"Sample lease {offset}", "tag": f"lease-{offset}",
            "leased_at": "2026-01-01T00:00:00Z", "expires_at": "2099-01-01T00:00:00Z",
            "state": "active", **status_field,
            "listeners": [socket(47110, "20")] if status == "listening" else [],
        })

    # The ID from /drift corresponds to a different bind in /ports.
    observed = [socket(47210, "100"), socket(47210, "200", "::1"), socket(47211, "300")]
    lists = {"schema": 1, "complete": True, "skipped_rows": 0}
    return {
        PORTS: {**lists, "apps": permanent, "leases": leases, "services": [], "unregistered": observed},
        "/api/v1/drift": {
            **lists, "listening_unclaimed": [socket(47210, "200")],
            "claimed_silent": [], "leases_expiring": [], "zone_conflicts": [],
            "counts": {
                "listening_unclaimed": 1, "claimed_silent": 0,
                "leases_expiring": 0, "zone_conflicts": 0,
            },
        },
        "/api/v1/apps": {"schema": 1, "apps": []},
        "/api/v1/zones": {"schema": 1, "zones": [], "conflicts": []},
    }
