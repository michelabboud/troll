"""Batch E behaviour in Chromium against the console embedded in troll."""

import asyncio
import json
import re
import socket as net
import unittest
from contextlib import ExitStack, asynccontextmanager, closing
from http.client import HTTPConnection
from urllib.parse import parse_qs, urlsplit

from playwright.async_api import Route, async_playwright, expect

from fixture import (
    CLAIM_PORT,
    CLAIM_PROJECT,
    CLAIM_SERVICE,
    LEASE_PROJECT,
    LOOPBACK,
    RELEASE_APP,
    RELEASE_COMPONENT,
    SHARED_PORT,
    SHARED_PROJECT,
    SHARED_SERVICE,
    STACK_PROJECT,
    WAIT_SECONDS,
    running_troll,
)


PORTS = "/dashboard/api/v1/ports"
CLAIMS = "/dashboard/api/v1/claims"
CLAIM_PATH = f"{CLAIMS}/{CLAIM_PORT}"
APPS = "/dashboard/api/v1/apps"
SINGLE_PORT_EFFECT = "Anything listening on this port keeps running. Troll never stops or signals it."
LISTED_PORTS_EFFECT = "Anything listening on any of the listed ports keeps running. Troll never stops or signals it."
POLL_INTERVAL_MS = 5_000
READ_FAILURE = "Fixture registry read failed."
OPEN_FAILURE = "Could not open this action: the registry could not be refreshed. Retry, then try again."
SUBMIT_FAILURE = "Could not read the current registry. Retry the read before submitting."
EXPECTED_CSP = (
    "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; "
    "img-src 'self' data:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
)


SNAPSHOT = "/dashboard/api/v1/snapshot"
DRIFT = "/dashboard/api/v1/drift"
ZONES = "/dashboard/api/v1/zones"


async def fulfill_snapshot(route, responses):
    await route.fulfill(json={
        "ports": responses[PORTS], "drift": responses[DRIFT],
        "apps": responses[APPS], "zones": responses[ZONES],
    })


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


async def expect_release_description(dialog, description):
    summary = dialog.locator("#dialog-scope > p")
    await expect(summary).to_be_visible()
    await expect(summary).to_have_text(description)
    await expect(dialog).to_have_accessible_description(description)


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
        reply = await page.goto(self.troll.origin + "/?screen=console")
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
        if method == "GET" and path.startswith("/dashboard/"):
            headers.setdefault("X-Troll-Token", self.troll.dashboard_token)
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

        token = self.troll.dashboard_token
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

            before = self.troll.registry_bytes()
            writes = mutations_from(page)
            dialog = await self.open_release(page)
            await expect_release_description(
                dialog, f"Remove the claim for {CLAIM_SERVICE} on port {CLAIM_PORT} from the registry. "
                f"{SINGLE_PORT_EFFECT}",
            )
            await dialog.get_by_role("button", name="Cancel").click()
            await expect(dialog).to_be_hidden()
            self.assertEqual(writes, [])
            self.assertEqual(self.troll.registry_bytes(), before)

            dialog = await self.open_release(page)
            await dialog.get_by_role("button", name="Confirm removal").click()
            await expect(dialog).to_be_hidden()
            result = page.locator("#action-result")
            await expect(result).to_contain_text("Claim released.")
            await expect(result).to_have_class("banner success")
            self.assertEqual(writes, [("DELETE", CLAIM_PATH)])
            self.assertEqual(self.registered_services(), [])


class LiveReleaseTests(ConsoleTestCase):
    def setUp(self):
        super().setUp()
        self.troll.seed_release_targets()

    def app_entries(self):
        status, app = self.http(f"{APPS}/{RELEASE_APP}")
        self.assertEqual(status, 200)
        self.assertEqual(len(app["entries"]), 2)
        return app["entries"]

    def registered_leases(self):
        status, ports = self.http(PORTS)
        self.assertEqual(status, 200)
        return ports["leases"]

    async def load_paused_console(self, page):
        await self.load_console(page)
        await page.get_by_role("button", name="Pause refresh").click()

    async def open_target_release(self, page, opener):
        await page.get_by_role("button", name=opener, exact=True).click()
        return page.get_by_role("dialog")

    async def confirm_release(self, page, dialog, label, path):
        async with page.expect_response(lambda reply: reply.request.method == "DELETE") as sent:
            await dialog.get_by_role("button", name=label, exact=True).click()
        reply = await sent.value
        self.assertEqual(urlsplit(reply.url).path, path)
        self.assertEqual(reply.status, 200)
        await expect(dialog).to_be_hidden()
        return reply.request

    async def test_release_dialogs_name_targets_and_cancel_without_writing(self):
        entries = self.app_entries()
        component, = (row for row in entries if row["component"] == RELEASE_COMPONENT)
        port = component["port"]
        component_target = f"{RELEASE_APP} component {RELEASE_COMPONENT} on port {port}"
        leases = self.registered_leases()
        solo, = (row for row in leases if row["project"] == LEASE_PROJECT)
        lease_target = f"lease on port {solo['port']}"
        group, = {row["group"] for row in leases if row["project"] == STACK_PROJECT}
        before = self.troll.registry_bytes()

        app_ports = [row["port"] for row in entries]
        for kind, opener, title, ports, description in (
            ("component", f"Remove component {component_target}",
             f"Remove component {RELEASE_COMPONENT} on port {port}", [port],
             f"Remove the {RELEASE_COMPONENT} component of {RELEASE_APP} on port {port} "
             f"from the registry. {SINGLE_PORT_EFFECT}"),
            ("shared service", f"Release {SHARED_PROJECT} on port {SHARED_PORT}",
             f"Release port {SHARED_PORT} · {SHARED_SERVICE}", [SHARED_PORT],
             f"Remove the shared service claim for {SHARED_SERVICE} on port {SHARED_PORT} "
             f"from the registry. {SINGLE_PORT_EFFECT} Review its dependent projects below."),
            ("app", f"Release app {RELEASE_APP}",
             f"Release app {RELEASE_APP}", app_ports,
             f"Remove {len(entries)} claims for {RELEASE_APP} from the registry. {LISTED_PORTS_EFFECT}"),
            ("lease", f"Release {lease_target}",
             f"Release lease on port {solo['port']}", [solo["port"]],
             f"Remove the lease for {LEASE_PROJECT} on port {solo['port']} "
             f"from the registry. {SINGLE_PORT_EFFECT}"),
            ("stack", f"Release stack {group}",
             f"Release stack {group}", [row["port"] for row in leases if row.get("group") == group],
             f"Remove all leases in stack {group} from the registry. {LISTED_PORTS_EFFECT}"),
        ):
            with self.subTest(release=kind):
                async with self.console_page() as page:
                    writes = mutations_from(page)
                    await self.load_paused_console(page)
                    dialog = await self.open_target_release(page, opener)
                    await expect(dialog).to_have_accessible_name(title)
                    await expect_release_description(dialog, description)
                    listed = dialog.locator("#dialog-scope > ul > li")
                    await expect(listed).to_have_count(len(ports))
                    for listed_port in ports:
                        await expect(listed.filter(has_text=f"Port {listed_port} (")).to_have_count(1)
                    await dialog.get_by_role("button", name="Cancel").click()
                    await expect(dialog).to_be_hidden()
                    self.assertEqual(writes, [])
                    self.assertEqual(self.troll.registry_bytes(), before)

    async def test_lease_release_sends_reviewed_tag(self):
        leases = self.registered_leases()
        solo, = (row for row in leases if row["project"] == LEASE_PROJECT)
        port = solo["port"]
        target = f"lease on port {port}"
        async with self.console_page() as page:
            await self.load_paused_console(page)
            dialog = await self.open_target_release(page, f"Release {target}")
            request = await self.confirm_release(page, dialog, "Release lease", f"/dashboard/api/v1/leases/{port}")
            self.assertEqual(await request.header_value("if-match"), solo["tag"])
            self.assertEqual(parse_qs(urlsplit(request.url).query), {"leased_at": [solo["leased_at"]]})
            await expect(page.locator("#action-result")).to_contain_text("Lease released.")
            self.assertCountEqual(
                [row["port"] for row in self.registered_leases()],
                [row["port"] for row in leases if row["port"] != port],
            )

    async def test_stack_release_sends_reviewed_group_tag(self):
        leases = self.registered_leases()
        stack = [row for row in leases if row["project"] == STACK_PROJECT]
        self.assertEqual(len(stack), 2)
        group, = {row["group"] for row in stack}
        tag, = {row["group_tag"] for row in stack}
        async with self.console_page() as page:
            await self.load_paused_console(page)
            dialog = await self.open_target_release(page, f"Release stack {group}")
            scope = dialog.locator("#dialog-scope > ul > li")
            await expect(scope).to_have_count(len(stack))
            for row in stack:
                await expect(scope.filter(has_text=f"Port {row['port']} (")).to_be_visible()
            request = await self.confirm_release(page, dialog, "Release stack", f"/dashboard/api/v1/lease-groups/{group}")
            self.assertEqual(await request.header_value("if-match"), tag)
            await expect(page.locator("#action-result")).to_contain_text(f"Stack {group} released.")
            self.assertCountEqual(
                [row["port"] for row in self.registered_leases()],
                [row["port"] for row in leases if row.get("group") != group],
            )

    async def test_app_release_requires_exact_name_and_confirmation(self):
        entries = self.app_entries()
        before = self.troll.registry_bytes()
        async with self.console_page() as page:
            writes = mutations_from(page)
            await self.load_paused_console(page)
            dialog = await self.open_target_release(page, f"Release app {RELEASE_APP}")
            name = dialog.get_by_label(f"Type {RELEASE_APP} to confirm", exact=True)
            confirm = dialog.get_by_role("button", name="Release app", exact=True)
            await name.fill(f"{RELEASE_APP}-wrong")
            await expect(confirm).to_be_disabled()
            await name.press("Enter")
            await expect(dialog).to_be_visible()
            self.assertEqual(writes, [])
            self.assertEqual(self.troll.registry_bytes(), before)

            await name.fill(RELEASE_APP)
            await expect(confirm).to_be_enabled()
            self.assertEqual(writes, [])
            self.assertEqual(self.troll.registry_bytes(), before)
            path = f"{APPS}/{RELEASE_APP}"
            request = await self.confirm_release(page, dialog, "Release app", path)
            self.assertEqual(parse_qs(urlsplit(request.url).query), {"confirm": [RELEASE_APP]})
            self.assertEqual(writes, [("DELETE", path)])
            await expect(page.locator("#action-result")).to_contain_text(f"Released app {RELEASE_APP}.")
            for row in entries:
                self.assertEqual(self.registered_services(row["port"]), [])

    async def test_shared_service_added_dependent_requires_review(self):
        async with self.console_page() as page:
            writes = mutations_from(page)
            await self.load_paused_console(page)
            dialog = await self.open_target_release(page, f"Release {SHARED_PROJECT} on port {SHARED_PORT}")
            scope = dialog.locator("#dialog-scope > ul")
            await expect(scope).to_contain_text(f"Used by {CLAIM_PROJECT}")
            await expect(scope).not_to_contain_text(RELEASE_APP)

            self.troll.cli("edit", str(SHARED_PORT), "--used-by", f"{CLAIM_PROJECT},{RELEASE_APP}")
            updated = self.troll.registry_bytes()
            confirm = dialog.get_by_role("button", name="Confirm removal")
            await confirm.click()
            await expect(dialog.locator("#dialog-status")).to_have_text(
                "The details changed. Review the updated scope before submitting."
            )
            await expect(scope).to_contain_text(CLAIM_PROJECT)
            await expect(scope).to_contain_text(RELEASE_APP)
            await expect(confirm).to_be_disabled()
            self.assertEqual(writes, [])

            await dialog.get_by_role("button", name="Review updated details").click()
            await expect(confirm).to_be_enabled()
            await dialog.get_by_role("button", name="Cancel").click()
            await expect(dialog).to_be_hidden()
            self.assertEqual(writes, [])
            self.assertEqual(self.troll.registry_bytes(), updated)


class RouteControlledConsoleTests(ConsoleTestCase):
    async def start_timed_console(self, page):
        reads = PortReads()
        await page.route(self.troll.origin + SNAPSHOT, reads.intercept)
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
            await expect(result).to_have_class("banner error")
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
        await expect(result).to_have_class("banner")
        self.assertEqual(reads.count, before_poll + (2 if fail else 1))
        await dialog.get_by_role("button", name="Cancel").click()
        self.assertEqual(writes, [])

    async def test_durability_error_uses_error_banner(self):
        async with self.console_page() as page:
            await self.load_console(page)
            dialog = await self.open_release(page)

            async def report_error(route):
                await route.fulfill(status=500, json={"error": {
                    "kind": "CommittedNotDurable", "message": "Fixture durability error.",
                }})

            # Simulate the durability error response without changing the fixture registry.
            await page.route(self.troll.origin + CLAIM_PATH, report_error)
            await dialog.get_by_role("button", name="Confirm removal").click()
            await expect(dialog).to_be_hidden()
            result = page.locator("#action-result")
            await expect(result).to_contain_text("Fixture durability error.")
            await expect(result).to_contain_text("The change was saved but may not be durable yet.")
            await expect(result).to_have_class("banner error")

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
            async def respond(route):
                await fulfill_snapshot(route, listener_responses())
            await page.route(self.troll.origin + SNAPSHOT, respond)
            await self.load_console(page)
            await page.get_by_role("button", name="Pause refresh").click()

            listener_filter = page.get_by_label("Listener", exact=True)
            registered = (
                ("#single-claim-rows", 47010),
                ("#lease-rows", 47110),
            )
            unregistered = page.locator("#unregistered-rows .entry")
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
                        await expect(rows.locator(".entry-facts > .state-line .state")).to_have_text(
                            [label] * len(offsets))
                    await expect(unregistered).to_have_count(observed)

            await listener_filter.select_option("all")
            for selector, _ in registered:
                await expect(page.locator(f"{selector} .entry")).to_have_count(6)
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
        "/dashboard/api/v1/drift": {
            **lists, "listening_unclaimed": [socket(47210, "200")],
            "claimed_silent": [], "leases_expiring": [], "zone_conflicts": [],
            "counts": {
                "listening_unclaimed": 1, "claimed_silent": 0,
                "leases_expiring": 0, "zone_conflicts": 0,
            },
        },
        APPS: {"schema": 1, "apps": []},
        "/dashboard/api/v1/zones": {"schema": 1, "zones": [], "conflicts": []},
    }


# ---------------------------------------------------------------------------
# Task 9.5: the acceptance matrix on the integrated binary
# ---------------------------------------------------------------------------

APPS_SCREEN = "/?screen=apps"
ASSET_TYPES = {
    "/style.css": "text/css; charset=utf-8",
    "/app.js": "text/javascript; charset=utf-8",
    "/actions.js": "text/javascript; charset=utf-8",
}
BROWSER_HEADERS = {
    "content-security-policy": EXPECTED_CSP,
    "x-content-type-options": "nosniff",
    "referrer-policy": "no-referrer",
    "x-frame-options": "DENY",
}
HOSTILE_PORT = CLAIM_PORT + 50
BIDI_PORT = CLAIM_PORT + 51
HOSTILE_TEXT = "<img src=x onerror=alert(1)>"
# Arabic, a right-to-left override and an isolate, written as escapes.
BIDI_TEXT = "\u062e\u062f\u0645\u0629 \u202etxt.exe\u202c \u2067mixed\u2069"

# Every addEventListener call, recorded before the page's scripts run and keyed
# by node identity, so a node without an id counts as well as one with an id.
# Only DOM nodes and the window are recorded.
# `window.listenerRegistrations()` returns the registrations on the page's own
# markup (the nodes present when parsing ends, before the deferred scripts run,
# plus the window and the document) as "node:type" in call order, and every
# node, static or built at runtime, that has one event type registered twice.
RECORD_LISTENERS = """() => {
    const add = EventTarget.prototype.addEventListener;
    const log = [];
    let staticNodes = null;
    const describe = node => node === window ? 'window' : node === document ? 'document'
        : node.id ? `#${node.id}` : node.localName + [...(node.attributes ?? [])]
            .filter(attribute => attribute.name.startsWith('data-') || attribute.name === 'href')
            .map(attribute => `[${attribute.name}="${attribute.value}"]`).join('');
    EventTarget.prototype.addEventListener = function(type, ...rest) {
        // DOM nodes and the window; not the abort signals that several requests share.
        if (this instanceof Node || this === window) log.push({node: this, type, key: `${describe(this)}:${type}`});
        return add.call(this, type, ...rest);
    };
    add.call(document, 'readystatechange', () => {
        if (document.readyState === 'interactive') {
            staticNodes = new Set([window, document, ...document.querySelectorAll('*')]);
        }
    });
    window.listenerRegistrations = () => {
        const counts = new Map();
        for (const {node, type, key} of log) {
            const types = counts.get(node) ?? new Map();
            types.set(type, {key, count: (types.get(type)?.count ?? 0) + 1});
            counts.set(node, types);
        }
        const duplicates = [...counts.values()].flatMap(types => [...types.values()])
            .filter(({count}) => count > 1).map(({key, count}) => `${key} x${count}`);
        return {
            ready: staticNodes !== null, total: log.length, duplicates,
            static: log.filter(({node}) => staticNodes?.has(node)).map(({key}) => key),
        };
    };
}"""

# The static controls without an id: a registration on each must be recorded.
UNNAMED_STATIC_CONTROLS = (
    'a[href="/?screen=console"][data-screen="console"]:click', 'a[href="/?screen=apps"][data-screen="apps"]:click',
    'button[data-drift="claimed_silent"]:click', 'button[data-drift="leases_expiring"]:click',
    'button[data-drift="listening_unclaimed"]:click', 'button[data-drift="zone_conflicts"]:click',
    'button[data-density="cards"]:click', 'button[data-density="list"]:click',
)

# Recorded before the page's scripts run: CSP violations and every listener registration.
RECORD_PAGE = """() => {
    window.cspViolations = [];
    document.addEventListener('securitypolicyviolation', event => {
        window.cspViolations.push(`${event.violatedDirective} ${event.blockedURI}`);
    });
    (""" + RECORD_LISTENERS + """)();
}"""

# Inline style and event-handler attributes anywhere in the live document.
DOCUMENT_INLINE_ATTRIBUTES = """() => [...document.querySelectorAll('*')].flatMap(node => [...node.attributes]
    .filter(attribute => attribute.name === 'style' || attribute.name.startsWith('on'))
    .map(attribute => `${node.id || node.localName} ${attribute.name}`))"""

# The registry text a selector's isolated nodes carry, and the direction of each.
ISOLATED_TEXT = """(text) => [...document.querySelectorAll('#registry-rows bdi')]
    .filter(node => node.textContent === text && node.offsetParent !== null)
    .map(node => ({dir: node.dir, children: node.childElementCount}))"""


class LiveInstallationTests(ConsoleTestCase):
    def setUp(self):
        super().setUp()
        self.troll.cli("claim", str(HOSTILE_PORT), "--project", "hostile-text", "--service", HOSTILE_TEXT,
                       "--bind", LOOPBACK)
        self.troll.cli("claim", str(BIDI_PORT), "--project", "bidi-text", "--service", BIDI_TEXT,
                       "--bind", LOOPBACK)

    async def test_console_requires_trusted_types_for_html_sinks(self):
        async with self.console_page() as page:
            await self.load_console(page)
            # Exercise the browser boundary independently of source spelling.
            refused = await page.evaluate("""() => {
                const node = document.createElement("div");
                const checks = [
                    () => { node["inner" + "HTML"] = "plain text"; },
                    () => node.insertAdjacentHTML("beforeend", "plain text"),
                    () => new DOMParser().parseFromString("plain text", "text/html"),
                    () => trustedTypes.createPolicy("test", {createHTML: text => text}),
                ];
                return checks.map(check => {
                    try { check(); return false; }
                    catch (error) { return error instanceof TypeError; }
                });
            }""")
            self.assertEqual(refused, [True, True, True, True])

    async def test_both_screens_load_once_with_production_headers_and_no_violations(self):
        for path, title in (("/?screen=console", "Port registry"), (APPS_SCREEN, "Apps and local ports")):
            with self.subTest(screen=path):
                async with self.console_page() as page:
                    requests, responses, dialogs, errors = [], {}, [], []
                    page.on("request", lambda request: requests.append(request))
                    page.on("response", lambda reply: responses.setdefault(urlsplit(reply.url).path, reply))
                    page.on("dialog", lambda dialog: dialogs.append(dialog.message))
                    page.on("console", lambda message: message.type == "error" and errors.append(message.text))
                    await page.add_init_script(f"({RECORD_PAGE})()")
                    await page.clock.install(time="2026-01-01T00:00:00Z")
                    await page.clock.pause_at("2026-01-01T01:00:00Z")
                    reply = await page.goto(self.troll.origin + path)
                    self.assertEqual(reply.status, 200)
                    await expect(page.locator("#claim-port")).to_be_enabled()
                    await expect(page.locator("main > h1")).to_have_text(title)
                    await expect(page.locator("#loading-status")).to_be_hidden()

                    headers = await reply.all_headers()
                    self.assertEqual(headers.get("content-type"), "text/html; charset=utf-8")
                    self.assertEqual(headers.get("cache-control"), "no-store")
                    for name, value in BROWSER_HEADERS.items():
                        self.assertEqual(headers.get(name), value, name)
                    token = await page.locator('meta[name="troll-token"]').get_attribute("content")
                    self.assertTrue(token == self.troll.dashboard_token, "the page token is not the service token")
                    for asset, content_type in ASSET_TYPES.items():
                        self.assertIn(asset, responses)
                        asset_headers = await responses[asset].all_headers()
                        self.assertEqual(responses[asset].status, 200, asset)
                        self.assertEqual(asset_headers.get("content-type"), content_type, asset)
                        for name, value in BROWSER_HEADERS.items():
                            self.assertEqual(asset_headers.get(name), value, f"{asset} {name}")
                        body = await responses[asset].text()
                        self.assertFalse(self.troll.dashboard_token in body, f"{asset} holds the session token")

                    # Every request stays on the service's origin, and none fetches a font.
                    self.assertEqual([request.url for request in requests
                                      if not request.url.startswith(self.troll.origin + "/")], [])
                    self.assertEqual([request.url for request in requests if request.resource_type == "font"], [])
                    # One startup refresh: each dashboard read once, with the poll clock paused.
                    startup = sorted([SNAPSHOT, "/dashboard/api/v1/parking"])
                    self.assertEqual(self.reads(requests), startup)
                    # A read scheduled by a timer would run before the first poll is due.
                    await page.clock.run_for(POLL_INTERVAL_MS - 1)
                    await asyncio.sleep(0.5)
                    self.assertEqual(self.reads(requests), startup)
                    # The poll itself reads both once more.
                    stamp = await page.locator("#last-refresh").get_attribute("datetime")
                    await page.clock.run_for(1)
                    await expect(page.locator("#last-refresh")).not_to_have_attribute("datetime", stamp)
                    self.assertEqual(self.reads(requests), sorted(startup * 2))
                    registrations = await page.evaluate("() => window.listenerRegistrations()")
                    self.assertTrue(registrations["ready"])
                    self.assertEqual(registrations["duplicates"], [])
                    for key in UNNAMED_STATIC_CONTROLS:
                        self.assertEqual(registrations["static"].count(key), 1, key)

                    await self.check_registry_text(page, path)
                    self.assertEqual(await page.evaluate(DOCUMENT_INLINE_ATTRIBUTES), [])
                    # Dialog content is built at runtime too.
                    await page.get_by_role("button", name=f"Release bidi-text on port {BIDI_PORT}").click()
                    dialog = page.get_by_role("dialog")
                    await expect(dialog.locator("#dialog-scope bdi").filter(has_text="txt.exe").first).to_have_attribute("dir", "auto")
                    self.assertEqual(await page.evaluate(DOCUMENT_INLINE_ATTRIBUTES), [])
                    await dialog.get_by_role("button", name="Cancel").click()
                    self.assertEqual(await page.evaluate("() => window.cspViolations"), [])
                    self.assertEqual(errors, [])
                    self.assertEqual(dialogs, [])

    @staticmethod
    def reads(requests):
        paths = (urlsplit(request.url).path for request in requests)
        return sorted(path for path in paths if path.startswith("/dashboard/api/"))

    async def check_registry_text(self, page, path):
        # The Console names a single claim by its project and shows the service as a
        # note; the Apps screen names it by its service.
        for text in (HOSTILE_TEXT, BIDI_TEXT):
            isolated = await page.evaluate(ISOLATED_TEXT, text)
            self.assertTrue(isolated, f"{path}: no isolated node holds {text!r}")
            self.assertEqual({(node["dir"], node["children"]) for node in isolated}, {("auto", 0)})
        rows = page.locator("#registry-rows")
        self.assertEqual(await rows.locator("img, script, iframe, object, embed").count(), 0)


class LivePollingTests(ConsoleTestCase):
    async def start_clocked(self, page):
        await page.clock.install(time="2026-01-01T00:00:00Z")
        await page.clock.pause_at("2026-01-01T01:00:00Z")
        await self.load_console(page)

    async def poll(self, page):
        last_refresh = page.locator("#last-refresh")
        previous = await last_refresh.get_attribute("datetime")
        await page.clock.run_for(POLL_INTERVAL_MS)
        await expect(last_refresh).not_to_have_attribute("datetime", previous)

    def seeded(self, port=CLAIM_PORT):
        status, check = self.http(f"{PORTS}/{port}")
        self.assertEqual(status, 200)
        row, = check["permanent"]
        return row

    async def test_phone_conflict_shows_saved_and_draft_names_before_review(self):
        for width, height in [(320, 700), (390, 844)]:
            with self.subTest(width=width):
                async with self.console_page() as page:
                    await page.set_viewport_size({"width": width, "height": height})
                    await self.load_console(page)
                    await page.get_by_role("button", name=f"Edit {CLAIM_PROJECT} on port {CLAIM_PORT}").click()
                    dialog = page.get_by_role("dialog")
                    draft = dialog.locator('[name="service"]')
                    await draft.fill("Orders draft")
                    saved = f"Orders live {width}"
                    self.troll.cli("edit", str(CLAIM_PORT), "--service", saved)
                    if width == 390:
                        await page.route(f"**{PORTS}/{CLAIM_PORT}*", lambda route: fail_read(route), times=1)
                    save = dialog.get_by_role("button", name="Save claim", exact=True)
                    await save.click()
                    if width == 390:
                        await dialog.get_by_role("button", name="Retry read").click()

                    current = dialog.locator("#dialog-current")
                    await expect(current).to_be_focused()
                    await expect(current).to_contain_text(saved)
                    await expect(current).to_contain_text("Orders draft")
                    await expect(dialog.locator("#dialog-error")).to_contain_text("changed while you were editing")
                    await expect(save).to_be_disabled()
                    use_saved = dialog.get_by_role("button", name="Use current values")
                    review = dialog.get_by_role("button", name="Review draft on current version")
                    for target in (dialog.locator("#dialog-error"), current, use_saved, review):
                        await expect(target).to_be_in_viewport(ratio=0.99)
                    await page.keyboard.press("Tab")
                    await expect(use_saved).to_be_focused()
                    await page.keyboard.press("Tab")
                    await expect(review).to_be_focused()
                    await draft.fill("Revised draft")
                    await expect(current).to_contain_text("Revised draft")
                    await page.keyboard.press("Escape")
                    await expect(dialog).to_be_hidden()
                    self.assertEqual(self.seeded()["service"], saved)

    async def test_an_open_edit_keeps_its_draft_over_two_polls_and_reviews_a_concurrent_edit(self):
        original = self.seeded()
        draft = "Draft service text"
        async with self.console_page() as page:
            await self.start_clocked(page)
            await page.get_by_role("button", name=f"Edit {CLAIM_PROJECT} on port {CLAIM_PORT}").click()
            dialog = page.get_by_role("dialog")
            service = dialog.locator('[name="service"]')
            await service.fill(draft)
            await service.evaluate("node => { window.draftInput = node; node.focus(); node.setSelectionRange(0, 5); }")

            self.troll.cli("edit", str(CLAIM_PORT), "--container", "concurrent-box")
            concurrent = self.seeded()
            await self.poll(page)
            await self.poll(page)
            # The row behind the dialog shows the concurrent edit ...
            await expect(page.locator(f'[id="permanent-port-{CLAIM_PORT}-127-0-0-1"]')).to_contain_text(
                "Container concurrent-box")
            # ... and the form keeps its node, draft, focus and selection.
            state = await service.evaluate("""node => ({
                same: node === window.draftInput, focused: document.activeElement === node,
                value: node.value, start: node.selectionStart, end: node.selectionEnd})""")
            self.assertEqual(state, {"same": True, "focused": True, "value": draft, "start": 0, "end": 5})

            save = dialog.get_by_role("button", name="Save claim", exact=True)
            async with page.expect_response(lambda reply: reply.request.method == "PATCH") as answer:
                await save.click()
            refused = await answer.value
            self.assertEqual(refused.status, 412)
            self.assertEqual(await refused.request.header_value("if-match"), original["tag"])
            current = dialog.locator("#dialog-current")
            await expect(current).to_contain_text("Changes since last review")
            await expect(current).to_contain_text("concurrent-box")
            await expect(page.locator("#dialog-status")).to_have_text(
                "This could be a replacement claim. Check the current details before applying your draft.")
            await expect(save).to_be_disabled()
            await expect(service).to_have_value(draft)
            self.assertEqual(self.seeded()["service"], CLAIM_SERVICE)

            await dialog.get_by_role("button", name="Review draft on current version", exact=True).click()
            await expect(page.locator("#dialog-status")).to_have_text(
                "Current version reviewed. Save to submit the draft.")
            async with page.expect_response(lambda reply: reply.request.method == "PATCH") as answer:
                await save.click()
            saved = await answer.value
            self.assertEqual(saved.status, 200)
            self.assertEqual(await saved.request.header_value("if-match"), concurrent["tag"])
            self.assertEqual(saved.request.post_data_json, {"service": draft})
            await expect(dialog).to_be_hidden()
            final = self.seeded()
            self.assertEqual((final["service"], final["container"]), (draft, "concurrent-box"))

    async def test_a_replaced_component_cannot_receive_the_old_edit(self):
        self.troll.seed_release_targets()
        status, app = self.http(f"{APPS}/{RELEASE_APP}")
        self.assertEqual(status, 200)
        component, = (row for row in app["entries"] if row["component"] == RELEASE_COMPONENT)
        port = component["port"]
        async with self.console_page() as page:
            await self.start_clocked(page)
            await page.get_by_role("button", name=f"Edit {RELEASE_APP} component {RELEASE_COMPONENT} on port {port}").click()
            dialog = page.get_by_role("dialog")
            await dialog.locator('[name="service"]').fill("Old edit")
            # The component is removed and a new one takes its key and port.
            self.troll.cli("app", "remove", RELEASE_APP, RELEASE_COMPONENT)
            self.troll.cli("claim", str(port), "--project", RELEASE_APP, "--service", "Replacement frontend",
                           "--component", RELEASE_COMPONENT, "--bind", LOOPBACK)
            replaced = self.troll.registry_bytes()
            await self.poll(page)
            save = dialog.get_by_role("button", name="Save claim", exact=True)
            async with page.expect_response(lambda reply: reply.request.method == "PATCH") as answer:
                await save.click()
            refused = await answer.value
            self.assertEqual(refused.status, 412)
            self.assertEqual(await refused.request.header_value("if-match"), component["tag"])
            await expect(dialog.locator("#dialog-current")).to_contain_text("Replacement frontend")
            await expect(dialog.locator("#dialog-status")).to_contain_text("replacement claim")
            await expect(save).to_be_disabled()
            await dialog.get_by_role("button", name="Cancel", exact=True).click()
            self.assertEqual(self.troll.registry_bytes(), replaced)
            self.assertEqual(self.seeded(port)["service"], "Replacement frontend")

    async def test_a_network_failure_keeps_stale_rows_until_retry(self):
        async with self.console_page() as page:
            await self.start_clocked(page)
            entry = page.locator(f'[id="permanent-port-{CLAIM_PORT}-127-0-0-1"]')
            await expect(entry).to_be_visible()

            async def drop(route):
                await route.abort("connectionrefused")

            await page.route(self.troll.origin + SNAPSHOT, drop)
            await self.poll_failure(page)
            banner = page.locator("#fetch-error")
            await expect(banner.get_by_role("alert")).to_contain_text("Could not refresh the registry.")
            await expect(banner.get_by_role("alert")).to_contain_text(
                "Showing stale data from the last successful refresh.")
            await expect(page.locator("#registry-rows")).to_have_class(re.compile(r"\bstale\b"))
            await expect(entry).to_be_visible()
            await page.unroute(self.troll.origin + SNAPSHOT, drop)
            await banner.get_by_role("button", name="Retry", exact=True).click()
            await expect(banner).to_be_hidden()
            await expect(page.locator("#registry-rows")).not_to_have_class(re.compile(r"\bstale\b"))
            await expect(entry).to_be_visible()

    async def poll_failure(self, page):
        await page.clock.run_for(POLL_INTERVAL_MS)
        await expect(page.locator("#fetch-error")).to_be_visible()


class LiveLinkTests(ConsoleTestCase):
    """Rendering either screen opens no connection to a displayed port."""

    def setUp(self):
        super().setUp()
        self.sockets = {}
        self.ipv6_unavailable = None
        for name, family, host in (("claimed", net.AF_INET, LOOPBACK), ("unclaimed", net.AF_INET, LOOPBACK),
                                   ("claimed-v6", net.AF_INET6, "::1")):
            listener = net.socket(family)
            self.addCleanup(listener.close)
            try:
                listener.bind((host, 0))
            except OSError as error:
                if family == net.AF_INET6:
                    self.ipv6_unavailable = f"::1 cannot be bound on this host: {error.strerror}"
                    continue
                raise
            listener.listen()
            listener.setblocking(False)
            self.sockets[name] = (listener, host, listener.getsockname()[1])
        for name in ("claimed", "claimed-v6"):
            if name in self.sockets:
                _, host, port = self.sockets[name]
                self.troll.cli("claim", str(port), "--project", f"link-{name}", "--service", f"Link {name}",
                               "--bind", host, "--web", "/ui")

    async def poll(self, page):
        last_refresh = page.locator("#last-refresh")
        previous = await last_refresh.get_attribute("datetime")
        await page.clock.run_for(POLL_INTERVAL_MS)
        await expect(last_refresh).not_to_have_attribute("datetime", previous)

    def assert_not_contacted(self):
        for name, (listener, _, _) in self.sockets.items():
            with self.subTest(socket=name), self.assertRaises(BlockingIOError):
                listener.accept()

    async def test_rendering_both_screens_and_layouts_contacts_no_displayed_port(self):
        async with self.console_page() as page:
            requests = []
            page.on("request", lambda request: requests.append(request.url))
            await page.clock.install(time="2026-01-01T00:00:00Z")
            await page.clock.pause_at("2026-01-01T01:00:00Z")
            await self.load_console(page)
            _, _, port = self.sockets["claimed"]
            link = page.get_by_role("link", name=f"Open link-claimed on port {port} (opens in a new tab)")
            await expect(link).to_have_attribute("href", f"http://127.0.0.1:{port}/ui")
            with self.subTest(case="IPv6 loopback claim"):
                if self.ipv6_unavailable:
                    self.skipTest(self.ipv6_unavailable)
                _, _, v6 = self.sockets["claimed-v6"]
                await expect(page.get_by_role("link", name=re.compile(rf"^Open link-claimed-v6 on port {v6}"))
                             ).to_have_attribute("href", f"http://[::1]:{v6}/ui")
            _, _, unclaimed = self.sockets["unclaimed"]
            await expect(page.get_by_role("button", name=f"Claim unregistered port {unclaimed} on {LOOPBACK}")
                         ).to_be_visible()
            for screen in ("Console", "Apps and local ports"):
                await page.get_by_role("link", name=screen, exact=True).click()
                await expect(page.locator("main > h1")).to_have_text(
                    "Port registry" if screen == "Console" else screen)
                for layout in ("List", "Cards"):
                    await page.get_by_role("button", name=layout, exact=True).click()
                    await self.poll(page)
            self.assertEqual([url for url in requests if not url.startswith(self.troll.origin + "/")], [])
            self.assert_not_contacted()
