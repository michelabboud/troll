"""Every console write against a live service, read back through the command line.

Each test seeds a disposable registry through `fixture.py` and drives the page
the service embeds. A write's method, route, query, `If-Match`, token, Origin
and JSON body are read from the request Chromium sent, compared with the
handler in `crates/troll/src/serve/api.rs`, and the result is read back with
`troll ... --json`. Where a test holds a request at the browser boundary to
change the registry under it, the request still reaches the live service.
"""

import asyncio
import json
import os
import re
import socket as net
import subprocess
from datetime import datetime, timezone
from urllib.parse import parse_qs, quote, urlsplit

from playwright.async_api import expect

from fixture import (
    CLAIM_PORT,
    CLAIM_PROJECT,
    CLAIM_SERVICE,
    LEASE_PROJECT,
    LOOPBACK,
    REGISTRY_HOME,
    RELEASE_APP,
    RELEASE_COMPONENT,
    SHARED_PORT,
    SHARED_PROJECT,
    STACK_PROJECT,
    WAIT_SECONDS,
)
from test_console import CLAIMS, ConsoleTestCase


WRITE_METHODS = {"POST", "PATCH", "DELETE", "PUT"}
SWEEP = "/dashboard/api/v1/sweep"
FOREIGN_ORIGIN = "https://fixture.invalid"
# Well formed, and not the token the fixture service published.
WRONG_TOKEN = "0" * 64
STALE_TAG = "0000000000000000"
CHANGED_SCOPE = "The details changed. Review the updated scope before submitting."
REVIEW_AGAIN = "Review the current details before confirming again."
TOKEN_REQUIRED = "a valid X-Troll-Token is required"
OK, CREATED = 200, 201


def is_dry_run(request):
    """A sweep preview is a POST that changes nothing."""
    if urlsplit(request.url).path != SWEEP:
        return False
    return bool((request.post_data_json or {}).get("dry_run"))


def instant(value):
    """An RFC 3339 instant from the registry, to the microsecond."""
    return datetime.fromisoformat(re.sub(r"(\.\d{6})\d+", r"\1", value).replace("Z", "+00:00"))


def field(dialog, name):
    """A dialog form control by its name; a field's label also holds its hint."""
    return dialog.locator(f'[name="{name}"]')


def dead_pid():
    """The PID of a child that has exited: a holder troll reads as not alive."""
    child = subprocess.Popen(["true"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
    child.wait(timeout=WAIT_SECONDS)
    if os.path.exists(f"/proc/{child.pid}"):
        raise RuntimeError("the exited child's PID is already in use again")
    return child.pid


class HeldWrite:
    """Hold the next matching write at the browser boundary until released."""

    def __init__(self, page, origin, pattern, method, *, dry_run=False):
        self.page, self.pattern, self.method = page, f"{origin}{pattern}", method
        self.dry_run = dry_run
        self.held = asyncio.get_running_loop().create_future()

    async def __aenter__(self):
        await self.page.route(self.pattern, self.intercept)
        return self

    async def __aexit__(self, *_):
        await self.page.unroute(self.pattern, self.intercept)

    async def intercept(self, route):
        request = route.request
        if request.method != self.method or is_dry_run(request) != self.dry_run or self.held.done():
            await route.fallback()
        else:
            self.held.set_result(route)

    async def route(self):
        return await asyncio.wait_for(self.held, WAIT_SECONDS)


class LiveMutationCase(ConsoleTestCase):
    def setUp(self):
        super().setUp()
        self.troll.seed_release_targets()

    def cli_json(self, *args):
        result = subprocess.run(
            self.troll.command(*args, "--json"), cwd=self.troll.directory, env=self.troll.env,
            stdin=subprocess.DEVNULL, capture_output=True, timeout=WAIT_SECONDS, check=True)
        return json.loads(result.stdout)

    def claims(self):
        listed = self.cli_json("list")
        return listed["apps"] + listed["services"]

    def claim(self, port):
        rows = [row for row in self.claims() if row["port"] == port]
        return rows[0] if len(rows) == 1 else None

    def leases(self):
        return self.cli_json("list")["leases"]

    def lease(self, port):
        rows = [row for row in self.leases() if row["port"] == port]
        return rows[0] if len(rows) == 1 else None

    def app(self, name):
        apps = [app for app in self.cli_json("app", "list")["apps"] if app["app"] == name]
        return apps[0] if apps else None

    def zone(self, label):
        zones = [zone for zone in self.cli_json("zone", "list")["zones"] if zone["label"] == label]
        return zones[0] if zones else None

    def record_writes(self, page):
        writes = []
        page.on("request", lambda request: request.method in WRITE_METHODS and writes.append(request))
        return writes

    async def open_paused(self, page, path="/?screen=console"):
        reply = await page.goto(self.troll.origin + path)
        self.assertEqual(reply.status, 200)
        await expect(page.locator("#claim-port")).to_be_enabled(timeout=WAIT_SECONDS * 1_000)
        await page.get_by_role("button", name="Pause refresh").click()
        await expect(page.get_by_role("button", name="Resume refresh")).to_be_visible()

    async def open_dialog(self, page, opener, title=None):
        await page.get_by_role("button", name=opener, exact=True).click()
        dialog = page.get_by_role("dialog")
        await expect(dialog).to_be_visible()
        if title is not None:
            await expect(dialog).to_have_accessible_name(title)
        return dialog

    async def describe(self, request):
        headers = await request.all_headers()
        parts = urlsplit(request.url)
        return {
            "method": request.method, "path": parts.path, "query": parse_qs(parts.query),
            "if_match": headers.get("if-match"), "origin": headers.get("origin"),
            # Compared here and kept out of every assertion message.
            "token": headers.get("x-troll-token") == self.troll.dashboard_token,
            "json": headers.get("content-type") == "application/json",
            "body": request.post_data_json,
        }

    async def submit(self, page, dialog, label, method):
        """Press the dialog's submit button and return the one write it sent and its reply."""
        async with page.expect_request(
            lambda request: request.method == method and not is_dry_run(request)) as sent:
            await dialog.get_by_role("button", name=label, exact=True).click()
        request = await sent.value
        response = await request.response()
        return await self.describe(request), response.status, await response.json()

    def assert_write(self, sent, method, path, *, body=None, if_match=None, query=None):
        if method == "POST" and path == "/dashboard/api/v1/leases":
            request_id = sent["body"]["request_id"]
            self.assertRegex(request_id, r"^[0-9a-f]{32}$")
            body = {**body, "request_id": request_id}
        self.assertEqual(sent, {
            "method": method, "path": path, "query": query or {}, "if_match": if_match,
            "origin": self.troll.origin, "token": True, "json": body is not None, "body": body,
        })

    async def expect_success(self, page, dialog, text):
        await expect(dialog).to_be_hidden()
        result = page.locator("#action-result")
        await expect(result).to_contain_text(text)
        await expect(result).to_have_class("banner success")


class LiveWriteTests(LiveMutationCase):
    """Each write the acceptance row lists, from the page, read back through the CLI."""

    async def test_claim_create_edit_and_release(self):
        port, project = CLAIM_PORT + 20, "mutation-claim"
        async with self.console_page() as page:
            writes = self.record_writes(page)
            await self.open_paused(page)
            dialog = await self.open_dialog(page, "Claim port", "Claim port")
            await field(dialog, "port").fill(str(port))
            await field(dialog, "project").fill(project)
            await field(dialog, "service").fill("Mutation claim")
            await field(dialog, "bind").fill(LOOPBACK)
            await field(dialog, "web_scheme").select_option("https")
            await field(dialog, "web").fill("/ui")
            sent, status, reply = await self.submit(page, dialog, "Claim port", "POST")
            self.assertEqual(status, 201)
            self.assert_write(sent, "POST", CLAIMS, body={
                "port": port, "project": project, "service": "Mutation claim", "role": "app",
                "bind": LOOPBACK, "web": "/ui", "web_scheme": "https",
            })
            await self.expect_success(page, dialog, "Claim registered.")
            created = self.claim(port)
            self.assertEqual(
                {key: created.get(key) for key in ("project", "service", "role", "bind", "web")},
                {"project": project, "service": "Mutation claim", "role": "app", "bind": LOOPBACK,
                 "web": {"scheme": "https", "path": "/ui"}})
            self.assertEqual(reply["tag"], created["tag"])

            dialog = await self.open_dialog(page, f"Edit {project} on port {port}")
            await field(dialog, "service").fill("Mutation claim, edited")
            await field(dialog, "container").fill("mutation-box")
            sent, status, _ = await self.submit(page, dialog, "Save claim", "PATCH")
            self.assertEqual(status, 200)
            self.assert_write(sent, "PATCH", f"{CLAIMS}/{port}", if_match=created["tag"],
                              body={"service": "Mutation claim, edited", "container": "mutation-box"})
            await self.expect_success(page, dialog, "Claim updated.")
            edited = self.claim(port)
            self.assertEqual((edited["service"], edited["container"], edited["web"]),
                             ("Mutation claim, edited", "mutation-box", {"scheme": "https", "path": "/ui"}))
            self.assertNotEqual(edited["tag"], created["tag"])

            dialog = await self.open_dialog(page, f"Release {project} on port {port}")
            sent, status, _ = await self.submit(page, dialog, "Confirm removal", "DELETE")
            self.assertEqual(status, 200)
            self.assert_write(sent, "DELETE", f"{CLAIMS}/{port}", if_match=edited["tag"])
            await self.expect_success(page, dialog, "Claim released.")
            self.assertIsNone(self.claim(port))
            self.assertEqual(len(writes), 3)

    async def test_app_reserve_add_remove_and_release(self):
        name = "mutation-app"
        path = f"/dashboard/api/v1/apps/{name}"
        async with self.console_page() as page:
            writes = self.record_writes(page)
            await self.open_paused(page)
            dialog = await self.open_dialog(page, "Reserve app", "Reserve app")
            await field(dialog, "app").fill(name)
            await field(dialog, "component_1").fill("web")
            await dialog.get_by_role("button", name="Add component", exact=True).click()
            await field(dialog, "component_2").fill("db:service")
            sent, status, reply = await self.submit(page, dialog, "Reserve app", "POST")
            self.assertEqual(status, 201)
            self.assert_write(sent, "POST", "/dashboard/api/v1/apps",
                              body={"app": name, "components": ["web", "db:service"], "pins": []})
            await self.expect_success(page, dialog, f"App reserved for {name}.")
            reserved = self.app(name)
            self.assertEqual([(row["component"], row["role"]) for row in reserved["entries"]],
                             [("web", "app"), ("db", "service")])
            self.assertEqual([row["port"] for row in reply["entries"]],
                             [row["port"] for row in reserved["entries"]])

            dialog = await self.open_dialog(page, f"Add components to {name}")
            await field(dialog, "component_1").fill("cache")
            sent, status, _ = await self.submit(page, dialog, "Add components", "POST")
            self.assertEqual(status, 201)
            self.assert_write(sent, "POST", f"{path}/components", body={"components": ["cache"], "pins": []})
            await self.expect_success(page, dialog, f"Components added for {name}.")
            cache, = (row for row in self.app(name)["entries"] if row["component"] == "cache")

            dialog = await self.open_dialog(
                page, f"Remove component {name} component cache on port {cache['port']}")
            sent, status, _ = await self.submit(page, dialog, "Confirm removal", "DELETE")
            self.assertEqual(status, 200)
            self.assert_write(sent, "DELETE", f"{path}/components/cache", if_match=cache["tag"])
            await self.expect_success(page, dialog, "Component removed.")
            remaining = self.app(name)
            self.assertEqual([row["component"] for row in remaining["entries"]], ["web", "db"])

            dialog = await self.open_dialog(page, f"Release app {name}")
            await dialog.get_by_label(f"Type {name} to confirm", exact=True).fill(name)
            sent, status, _ = await self.submit(page, dialog, "Release app", "DELETE")
            self.assertEqual(status, 200)
            self.assert_write(sent, "DELETE", path, if_match=remaining["tag"], query={"confirm": [name]})
            await self.expect_success(page, dialog, f"Released app {name}.")
            self.assertIsNone(self.app(name))
            self.assertEqual([row for row in self.claims() if row["project"] == name], [])
            self.assertEqual(len(writes), 4)

    async def test_lease_take_edit_renew_and_release_use_the_created_identity(self):
        project, holder_pid = "mutation-lease", os.getpid()
        async with self.console_page() as page:
            writes = self.record_writes(page)
            await self.open_paused(page)
            dialog = await self.open_dialog(page, "Take lease", "Take lease")
            await field(dialog, "project").fill(project)
            await field(dialog, "purpose").fill("Mutation lease")
            await field(dialog, "duration").fill("2h")
            await field(dialog, "pid").fill(str(holder_pid))
            sent, status, created = await self.submit(page, dialog, "Take lease", "POST")
            self.assertEqual(status, 201)
            self.assert_write(sent, "POST", "/dashboard/api/v1/leases", body={
                "project": project, "purpose": "Mutation lease", "duration": "2h", "pid": holder_pid,
            })
            await self.expect_success(page, dialog, "Lease taken.")
            port, leased_at = created["port"], created["leased_at"]
            receipt = page.locator("#action-result")
            await expect(receipt).to_contain_text(created["holder"])
            await expect(receipt).to_contain_text(leased_at)
            # The reply's port and start time identify the lease the CLI reads back.
            row = self.lease(port)
            self.assertEqual((row["project"], row["leased_at"], row["holder_pid"], row["state"]),
                             (project, leased_at, holder_pid, "active"))

            dialog = await self.open_dialog(page, f"Edit lease on port {port}")
            await field(dialog, "purpose").fill("Mutation lease, edited")
            sent, status, _ = await self.submit(page, dialog, "Save lease", "PATCH")
            self.assertEqual(status, 200)
            self.assert_write(sent, "PATCH", f"/dashboard/api/v1/leases/{port}", if_match=row["tag"],
                              body={"purpose": "Mutation lease, edited"})
            await self.expect_success(page, dialog, "Lease updated.")
            edited = self.lease(port)
            self.assertEqual((edited["purpose"], edited["leased_at"], edited["expires_at"]),
                             ("Mutation lease, edited", leased_at, row["expires_at"]))

            dialog = await self.open_dialog(page, f"Renew lease on port {port}")
            await field(dialog, "duration").fill("3h")
            sent, status, _ = await self.submit(page, dialog, "Renew lease", "POST")
            self.assertEqual(status, 200)
            self.assert_write(sent, "POST", f"/dashboard/api/v1/leases/{port}/renew",
                              body={"leased_at": leased_at, "duration": "3h"}, if_match=edited["tag"])
            await self.expect_success(page, dialog, "Lease renewed.")
            renewed = self.lease(port)
            self.assertEqual(renewed["leased_at"], leased_at)
            self.assertGreater(renewed["expires_at"], edited["expires_at"])
            # The meter is recalculated from the renewed expiry, with no urgency.
            entry = page.locator("#lease-rows .entry").filter(
                has=page.get_by_role("button", name=f"Release lease on port {port}", exact=True))
            meter = entry.get_by_role("meter")
            total = (instant(renewed["expires_at"]) - instant(leased_at)).total_seconds()
            await expect(meter).to_have_class("lease-meter")
            reading = await meter.evaluate("node => [node.max, node.value]")
            self.assertAlmostEqual(reading[0], total, delta=0.01)
            self.assertLess(abs(reading[1] - (instant(renewed["expires_at"]) - datetime.now(timezone.utc))
                                .total_seconds()), 60)
            await expect(entry.locator(".expiry .state")).to_have_count(0)

            dialog = await self.open_dialog(page, f"Release lease on port {port}")
            sent, status, _ = await self.submit(page, dialog, "Release lease", "DELETE")
            self.assertEqual(status, 200)
            self.assert_write(sent, "DELETE", f"/dashboard/api/v1/leases/{port}", if_match=renewed["tag"],
                              query={"leased_at": [leased_at]})
            await self.expect_success(page, dialog, "Lease released.")
            self.assertIsNone(self.lease(port))
            self.assertEqual(len(writes), 4)

    async def test_lost_lease_reply_retries_one_allocation(self):
        async with self.console_page() as page:
            await self.open_paused(page)
            dialog = await self.open_dialog(page, "Take lease", "Take lease")
            await field(dialog, "project").fill("retry-one")
            await field(dialog, "purpose").fill("Lost reply")
            ids = []

            async def lose_first_reply(route):
                ids.append(route.request.post_data_json["request_id"])
                response = await route.fetch()
                if len(ids) == 1:
                    await route.abort()
                else:
                    await route.fulfill(response=response)

            await page.route("**/api/v1/leases", lose_first_reply)
            await dialog.get_by_role("button", name="Take lease", exact=True).click()
            await expect(dialog).to_contain_text("outcome is uncertain")
            await dialog.get_by_role("button", name="Take lease", exact=True).click()
            await self.expect_success(page, dialog, "Lease taken.")
            self.assertEqual(len(ids), 2)
            self.assertEqual(ids[0], ids[1])
            self.assertEqual(len([r for r in self.leases() if r["project"] == "retry-one"]), 1)

    async def test_stack_take_renew_and_release(self):
        project = "mutation-stack"
        async with self.console_page() as page:
            writes = self.record_writes(page)
            await self.open_paused(page)
            dialog = await self.open_dialog(page, "Take stack", "Take stack")
            await field(dialog, "project").fill(project)
            await field(dialog, "purpose").fill("Mutation stack")
            await field(dialog, "group").fill("web, api")
            sent, status, created = await self.submit(page, dialog, "Take stack", "POST")
            self.assertEqual(status, 201)
            self.assert_write(sent, "POST", "/dashboard/api/v1/leases", body={
                "project": project, "purpose": "Mutation stack", "group": ["web", "api"],
            })
            group = created["group"]
            await self.expect_success(page, dialog, f"Stack {group} leased.")
            members = [row for row in self.leases() if row.get("group") == group]
            self.assertEqual(sorted((row["component"], row["port"], row["leased_at"]) for row in members),
                             sorted((row["component"], row["port"], row["leased_at"]) for row in created["leases"]))

            dialog = await self.open_dialog(page, f"Renew stack {group}")
            sent, status, _ = await self.submit(page, dialog, "Renew stack", "POST")
            self.assertEqual(status, 200)
            self.assert_write(sent, "POST", f"/dashboard/api/v1/lease-groups/{group}/renew", body={},
                              if_match=created["group_tag"])
            await self.expect_success(page, dialog, f"Stack {group} renewed.")
            renewed = {row["port"]: row for row in self.leases() if row.get("group") == group}
            for row in members:
                self.assertGreater(renewed[row["port"]]["expires_at"], row["expires_at"])
            tag, = {row["group_tag"] for row in renewed.values()}

            dialog = await self.open_dialog(page, f"Release stack {group}")
            sent, status, _ = await self.submit(page, dialog, "Release stack", "DELETE")
            self.assertEqual(status, 200)
            self.assert_write(sent, "DELETE", f"/dashboard/api/v1/lease-groups/{group}", if_match=tag)
            await self.expect_success(page, dialog, f"Stack {group} released.")
            self.assertEqual([row for row in self.leases() if row.get("group") == group], [])
            self.assertEqual(len(writes), 3)

    async def test_zone_add_edit_disable_enable_and_remove(self):
        label = "mutation-zone"
        path = f"/dashboard/api/v1/zones/{label}"
        async with self.console_page() as page:
            writes = self.record_writes(page)
            await self.open_paused(page)
            dialog = await self.open_dialog(page, "Add zone", "Add red zone")
            await field(dialog, "label").fill(label)
            await field(dialog, "ports").fill(
                f"{CLAIM_PORT}, 47950-47952")
            await field(dialog, "reason").fill("Mutation zone")
            sent, status, _ = await self.submit(page, dialog, "Add zone", "POST")
            self.assertEqual(status, 201)
            self.assert_write(sent, "POST", "/dashboard/api/v1/zones", body={
                "label": label, "reason": "Mutation zone", "ports": [str(CLAIM_PORT), "47950-47952"],
                "enabled": True,
            })
            await self.expect_success(page, dialog, f"Added zone {label}")
            added = self.zone(label)
            self.assertEqual((added["ports"], added["reason"], added["enabled"]),
                             ([str(CLAIM_PORT), "47950-47952"], "Mutation zone", True))
            conflicts = self.cli_json("zone", "list")["conflicts"]
            self.assertIn({"label": label, "port": CLAIM_PORT, "tier": "permanent", "project": CLAIM_PROJECT},
                          conflicts)

            dialog = await self.open_dialog(page, f"Edit zone {label}")
            await field(dialog, "ports").fill("47950-47952")
            await field(dialog, "reason").fill("")
            sent, status, _ = await self.submit(page, dialog, "Save zone", "PATCH")
            self.assertEqual(status, 200)
            self.assert_write(sent, "PATCH", path, if_match=added["tag"],
                              body={"reason": None, "ports": ["47950-47952"]})
            await self.expect_success(page, dialog, f"Updated zone {label}")
            edited = self.zone(label)
            self.assertEqual((edited["ports"], edited.get("reason"), edited["enabled"]),
                             (["47950-47952"], None, True))

            previous = edited
            for verb, enabled in (("Disable", False), ("Enable", True)):
                with self.subTest(toggle=verb):
                    dialog = await self.open_dialog(page, f"{verb} zone {label}", f"{verb} zone {label}")
                    sent, status, _ = await self.submit(page, dialog, f"{verb} zone", "PATCH")
                    self.assertEqual(status, 200)
                    self.assert_write(sent, "PATCH", path, if_match=previous["tag"], body={"enabled": enabled})
                    await self.expect_success(page, dialog, f"{verb}d zone {label}")
                    current = self.zone(label)
                    self.assertEqual((current["enabled"], current["ports"]), (enabled, ["47950-47952"]))
                    previous = current

            dialog = await self.open_dialog(page, f"Remove zone {label}", f"Remove zone {label}")
            sent, status, _ = await self.submit(page, dialog, "Remove zone", "DELETE")
            self.assertEqual(status, 200)
            self.assert_write(sent, "DELETE", path, if_match=previous["tag"])
            await self.expect_success(page, dialog, f"Removed zone {label}")
            self.assertIsNone(self.zone(label))
            self.assertEqual(len(writes), 5)

    async def test_partial_scan_still_allows_claim_and_rename(self):
        listener = net.socket()
        self.addCleanup(listener.close)
        listener.bind((LOOPBACK, 0))
        listener.listen()
        port = listener.getsockname()[1]

        async def partial_scan(route):
            response = await route.fetch()
            snapshot = await response.json()
            for key in ("ports", "drift"):
                snapshot[key].update(complete=False, incomplete_protocols=["udp"])
            await route.fulfill(response=response, json=snapshot)

        async with self.console_page() as page:
            await page.route("**/api/v1/snapshot", partial_scan)
            await self.open_paused(page)
            await expect(page.locator("#scan-warning")).to_contain_text("incomplete for UDP")
            dialog = await self.open_dialog(page, f"Claim unregistered port {port} on {LOOPBACK}", "Claim port")
            await field(dialog, "project").fill("partial-scan")
            await field(dialog, "service").fill("Preview")
            await self.submit(page, dialog, "Claim port", "POST")
            await self.expect_success(page, dialog, "Claim registered.")
            dialog = await self.open_dialog(page, f"Edit partial-scan on port {port}")
            await field(dialog, "service").fill("Named preview")
            await self.submit(page, dialog, "Save claim", "PATCH")
            await self.expect_success(page, dialog, "Claim updated.")
            self.assertEqual(self.claim(port)["service"], "Named preview")
            await expect(page.locator("#scan-warning")).to_contain_text("incomplete for UDP")

    async def test_claim_from_a_listener_keeps_it_listening(self):
        listener = net.socket()
        self.addCleanup(listener.close)
        listener.bind((LOOPBACK, 0))
        listener.listen()
        port = listener.getsockname()[1]
        async with self.console_page() as page:
            writes = self.record_writes(page)
            await self.open_paused(page)
            dialog = await self.open_dialog(page, f"Claim unregistered port {port} on {LOOPBACK}", "Claim port")
            await expect(field(dialog, "port")).to_have_value(str(port))
            await expect(field(dialog, "bind")).to_have_value(LOOPBACK)
            await field(dialog, "project").fill("mutation-listener")
            await field(dialog, "service").fill("Claimed listener")
            sent, status, _ = await self.submit(page, dialog, "Claim port", "POST")
            self.assertEqual(status, 201)
            self.assert_write(sent, "POST", CLAIMS, body={
                "port": port, "project": "mutation-listener", "service": "Claimed listener", "role": "app",
                "bind": LOOPBACK,
            })
            await self.expect_success(page, dialog, "Claim registered.")
            claimed = self.claim(port)
            self.assertEqual((claimed["project"], claimed["status"]), ("mutation-listener", "listening"))
            # The claimed socket's entry offers no release of the listener itself, only of the claim.
            entry = page.locator(f'[id="permanent-port-{port}-127-0-0-1"]')
            await expect(entry.get_by_role("button", name=f"Release mutation-listener on port {port}")).to_be_visible()
            await expect(page.locator("#unregistered-rows").get_by_role(
                "button", name=f"Claim unregistered port {port} on {LOOPBACK}")).to_have_count(0)
            self.assertEqual(len(writes), 1)
        # The listening socket is still open and accepts a connection.
        with net.create_connection((LOOPBACK, port), timeout=WAIT_SECONDS):
            accepted, _ = listener.accept()
            accepted.close()


class LiveConcurrencyTests(LiveMutationCase):
    """Registry changes under an open or a sent confirmation."""

    async def test_shared_service_release_refuses_a_dependent_added_after_review(self):
        tag = self.claim(SHARED_PORT)["tag"]
        path = f"{CLAIMS}/{SHARED_PORT}"
        async with self.console_page() as page:
            await self.open_paused(page)
            dialog = await self.open_dialog(page, f"Release {SHARED_PROJECT} on port {SHARED_PORT}")
            scope = dialog.locator("#dialog-scope > ul")
            await expect(scope).to_contain_text(f"Used by {CLAIM_PROJECT}")
            async with HeldWrite(page, self.troll.origin, path + "*", "DELETE") as held:
                await dialog.get_by_role("button", name="Confirm removal", exact=True).click()
                route = await held.route()
                first = await self.describe(route.request)
                # A dependent arrives after the preflight read and before the write.
                self.troll.cli("edit", str(SHARED_PORT), "--used-by", f"{CLAIM_PROJECT},{RELEASE_APP}")
                changed = self.troll.registry_bytes()
                async with page.expect_response(lambda reply: reply.request.method == "DELETE") as answer:
                    await route.continue_()
                refused = await answer.value
            self.assert_write(first, "DELETE", path, if_match=tag, query={"force_shared": ["true"]})
            self.assertEqual(refused.status, 412)
            await expect(dialog.locator("#dialog-status")).to_have_text(REVIEW_AGAIN)
            await expect(scope).to_contain_text(RELEASE_APP)
            confirm = dialog.get_by_role("button", name="Confirm removal", exact=True)
            await expect(confirm).to_be_disabled()
            self.assertEqual(self.troll.registry_bytes(), changed)

            await dialog.get_by_role("button", name="Review updated details", exact=True).click()
            current = self.claim(SHARED_PORT)
            self.assertEqual(current["used_by"], [CLAIM_PROJECT, RELEASE_APP])
            sent, status, _ = await self.submit(page, dialog, "Confirm removal", "DELETE")
            self.assertEqual(status, 200)
            self.assert_write(sent, "DELETE", path, if_match=current["tag"], query={"force_shared": ["true"]})
            await self.expect_success(page, dialog, "Claim released.")
            self.assertIsNone(self.claim(SHARED_PORT))

    async def test_edit_and_release_select_the_reviewed_bind_after_a_concurrent_edit(self):
        # Current allocation policy prevents creating legacy duplicates via CLI.
        # Add a second bind only to this isolated test registry before opening the page.
        path = self.troll.config.parent / REGISTRY_HOME / "registry.toml"
        self.troll._require_inside(path, "registry.toml")
        with path.open("a", encoding="utf-8") as registry:
            registry.write(f"""
[[permanent]]
port = {CLAIM_PORT}
bind = "127.0.0.2"
project = "{CLAIM_PROJECT}"
service = "Other address"
claimed_by = "browser-test"
claimed = "2026-01-01"
""")
        def rows():
            return {row["bind"]: row for row in self.claims() if row["port"] == CLAIM_PORT}
        original = rows()
        target = "127.0.0.2"
        async with self.console_page() as page:
            await self.open_paused(page)
            label = f"{CLAIM_PROJECT} on port {CLAIM_PORT} on {target}"
            dialog = await self.open_dialog(page, "Edit " + label)
            await field(dialog, "service").fill("Edited second address")
            self.troll.cli("edit", str(CLAIM_PORT), "--tag", original[target]["tag"], "--container", "changed")
            _, status, _ = await self.submit(page, dialog, "Save claim", "PATCH")
            self.assertEqual(status, 412)
            await dialog.get_by_role("button", name="Review draft on current version", exact=True).click()
            sent, status, _ = await self.submit(page, dialog, "Save claim", "PATCH")
            self.assertEqual(status, 200)
            await self.expect_success(page, dialog, "Claim updated.")
            current = rows()
            self.assertEqual(current[target]["service"], "Edited second address")
            self.assertEqual(current[target]["container"], "changed")
            self.assertEqual(current[LOOPBACK]["tag"], original[LOOPBACK]["tag"])
            dialog = await self.open_dialog(page, "Release " + label)
            sent, status, _ = await self.submit(page, dialog, "Confirm removal", "DELETE")
            self.assertEqual(status, 200)
            self.assertEqual(sent["if_match"], current[target]["tag"])
            self.assertEqual({bind: row["tag"] for bind, row in rows().items()},
                             {LOOPBACK: original[LOOPBACK]["tag"]})

    async def test_app_release_blocks_external_dependents_before_writing(self):
        async with self.console_page() as page:
            writes = self.record_writes(page)
            await self.open_paused(page, "/?screen=apps")
            dialog = await self.open_dialog(page, f"Release app {SHARED_PROJECT}")
            await expect(dialog.locator("#dialog-scope")).to_contain_text("Other projects depend")
            await expect(dialog.locator("#dialog-scope")).to_contain_text(CLAIM_PROJECT)
            await dialog.get_by_label(f"Type {SHARED_PROJECT} to confirm", exact=True).fill(SHARED_PROJECT)
            await expect(dialog.get_by_role("button", name="Release app", exact=True)).to_be_disabled()
            self.assertEqual(writes, [])

    async def test_app_release_refuses_a_changed_member_set(self):
        app = self.app(RELEASE_APP)
        path = f"/dashboard/api/v1/apps/{RELEASE_APP}"
        async with self.console_page() as page:
            await self.open_paused(page)
            dialog = await self.open_dialog(page, f"Release app {RELEASE_APP}")
            members = dialog.locator("#dialog-scope > ul > li")
            await expect(members).to_have_count(2)
            await dialog.get_by_label(f"Type {RELEASE_APP} to confirm", exact=True).fill(RELEASE_APP)
            async with HeldWrite(page, self.troll.origin, path + "*", "DELETE") as held:
                await dialog.get_by_role("button", name="Release app", exact=True).click()
                route = await held.route()
                first = await self.describe(route.request)
                self.troll.cli("app", "add", RELEASE_APP, "--components", "late", "--bind", LOOPBACK)
                changed = self.troll.registry_bytes()
                async with page.expect_response(lambda reply: reply.request.method == "DELETE") as answer:
                    await route.continue_()
                refused = await answer.value
            self.assert_write(first, "DELETE", path, if_match=app["tag"], query={"confirm": [RELEASE_APP]})
            self.assertEqual(refused.status, 412)
            await expect(dialog.locator("#dialog-status")).to_have_text(REVIEW_AGAIN)
            await expect(members).to_have_count(3)
            confirm = dialog.get_by_role("button", name="Release app", exact=True)
            await expect(confirm).to_be_disabled()
            self.assertEqual(self.troll.registry_bytes(), changed)

            await dialog.get_by_role("button", name="Review updated details", exact=True).click()
            current = self.app(RELEASE_APP)
            self.assertNotEqual(current["tag"], app["tag"])
            sent, status, reply = await self.submit(page, dialog, "Release app", "DELETE")
            self.assertEqual(status, 200)
            self.assert_write(sent, "DELETE", path, if_match=current["tag"], query={"confirm": [RELEASE_APP]})
            self.assertEqual(len(reply["entries"]), 3)
            await self.expect_success(page, dialog, f"Released app {RELEASE_APP}.")
            self.assertIsNone(self.app(RELEASE_APP))

    async def test_stack_release_refuses_a_membership_changed_after_review(self):
        await self.stack_membership_race(renew=False)

    async def test_stack_renew_refuses_a_membership_changed_after_review(self):
        await self.stack_membership_race(renew=True)

    async def stack_membership_race(self, *, renew):
        created = self.cli_json("lease", "--project", "mutation-stack-race", "--purpose", "Race stack",
                                "--group", "web,api", "--for", "1h", "--bind", LOOPBACK)
        group = created["group"]
        web, = (row for row in created["leases"] if row["component"] == "web")
        api, = (row for row in created["leases"] if row["component"] == "api")
        reviewed_tag, = {row["group_tag"] for row in self.leases() if row.get("group") == group}
        action = "Renew stack" if renew else "Release stack"
        method = "POST" if renew else "DELETE"
        body = {} if renew else None
        path = f"/dashboard/api/v1/lease-groups/{group}" + ("/renew" if renew else "")
        async with self.console_page() as page:
            await self.open_paused(page)
            dialog = await self.open_dialog(page, f"{action} {group}")
            members = dialog.locator("#dialog-scope > ul > li")
            await expect(members).to_have_count(2)
            async with HeldWrite(page, self.troll.origin, path, method) as held:
                await dialog.get_by_role("button", name=action, exact=True).click()
                route = await held.route()
                first = await self.describe(route.request)
                # A member leaves the stack after the preflight read and before the write.
                self.troll.cli("release", str(web["port"]), "--leased-at", web["leased_at"])
                changed = self.troll.registry_bytes()
                async with page.expect_response(lambda reply: reply.request.method == method) as answer:
                    await route.continue_()
                refused = await answer.value
            self.assert_write(first, method, path, body=body, if_match=reviewed_tag)
            self.assertEqual(refused.status, 412)
            self.assertEqual(self.troll.registry_bytes(), changed)
            await expect(dialog.locator("#dialog-status")).to_have_text(REVIEW_AGAIN)
            await expect(members).to_have_count(1)
            await expect(members).to_contain_text(f"Port {api['port']} ")
            confirm = dialog.get_by_role("button", name=action, exact=True)
            await expect(confirm).to_be_disabled()

            await dialog.get_by_role("button", name="Review updated details", exact=True).click()
            remaining, = (row for row in self.leases() if row.get("group") == group)
            self.assertNotEqual(remaining["group_tag"], reviewed_tag)
            sent, status, reply = await self.submit(page, dialog, action, method)
            self.assertEqual(status, 200)
            self.assert_write(sent, method, path, body=body, if_match=remaining["group_tag"])
            self.assertEqual([row["port"] for row in reply["leases"]], [api["port"]])
            verb = "renewed" if renew else "released"
            await self.expect_success(page, dialog, f"Stack {group} {verb}.")
            self.assertEqual([row["port"] for row in self.leases() if row.get("group") == group],
                             [api["port"]] if renew else [])

    async def test_lease_release_refuses_a_purpose_edited_after_review(self):
        reply = self.cli_json("lease", "--project", "mutation-edited", "--purpose", "Reviewed purpose",
                              "--for", "1h", "--bind", LOOPBACK)
        port, leased_at = reply["port"], reply["leased_at"]
        reviewed_tag = self.lease(port)["tag"]
        path = f"/dashboard/api/v1/leases/{port}"
        async with self.console_page() as page:
            await self.open_paused(page)
            dialog = await self.open_dialog(page, f"Release lease on port {port}")
            scope = dialog.locator("#dialog-scope > ul")
            await expect(scope).to_contain_text("Reviewed purpose")
            async with HeldWrite(page, self.troll.origin, path + "*", "DELETE") as held:
                await dialog.get_by_role("button", name="Release lease", exact=True).click()
                route = await held.route()
                first = await self.describe(route.request)
                # The purpose changes after the preflight read and before the write.
                self.troll.cli("lease-edit", str(port), "--purpose", "Edited purpose")
                changed = self.troll.registry_bytes()
                async with page.expect_response(lambda reply: reply.request.method == "DELETE") as answer:
                    await route.continue_()
                refused = await answer.value
            self.assert_write(first, "DELETE", path, if_match=reviewed_tag, query={"leased_at": [leased_at]})
            self.assertEqual(refused.status, 412)
            self.assertEqual(self.troll.registry_bytes(), changed)
            await expect(dialog.locator("#dialog-status")).to_have_text(REVIEW_AGAIN)
            await expect(scope).to_contain_text("Edited purpose")
            await expect(dialog.locator(".previous-scope")).to_contain_text("Reviewed purpose")
            confirm = dialog.get_by_role("button", name="Release lease", exact=True)
            await expect(confirm).to_be_disabled()

            await dialog.get_by_role("button", name="Review updated details", exact=True).click()
            current = self.lease(port)
            self.assertEqual((current["purpose"], current["leased_at"]), ("Edited purpose", leased_at))
            self.assertNotEqual(current["tag"], reviewed_tag)
            sent, status, _ = await self.submit(page, dialog, "Release lease", "DELETE")
            self.assertEqual(status, 200)
            self.assert_write(sent, "DELETE", path, if_match=current["tag"], query={"leased_at": [leased_at]})
            await self.expect_success(page, dialog, "Lease released.")
            self.assertIsNone(self.lease(port))

    def replace_lease(self, port, first_start):
        """Release the lease at `port` and lease the port again: a new start time and tag."""
        self.troll.cli("release", str(port), "--leased-at", first_start)
        again = self.cli_json("lease", "--project", "mutation-replaced", "--purpose", "Second lease",
                              "--for", "1h", "--bind", LOOPBACK)
        self.assertEqual(again["port"], port, "the allocator did not reuse the released port")
        self.assertNotEqual(again["leased_at"], first_start)
        return again

    async def test_a_replaced_lease_is_not_released_by_the_reviewed_identity(self):
        reply = self.cli_json("lease", "--project", "mutation-replaced", "--purpose", "First lease",
                              "--for", "1h", "--bind", LOOPBACK)
        port, first_start = reply["port"], reply["leased_at"]
        reviewed_tag = self.lease(port)["tag"]
        path = f"/dashboard/api/v1/leases/{port}"
        async with self.console_page() as page:
            await self.open_paused(page)
            dialog = await self.open_dialog(page, f"Release lease on port {port}")
            async with HeldWrite(page, self.troll.origin, path + "*", "DELETE") as held:
                await dialog.get_by_role("button", name="Release lease", exact=True).click()
                route = await held.route()
                first = await self.describe(route.request)
                again = self.replace_lease(port, first_start)
                replaced = self.troll.registry_bytes()
                async with page.expect_response(lambda reply: reply.request.method == "DELETE") as answer:
                    await route.continue_()
                refused = await answer.value
            # The held release carries the reviewed tag and start time; the tag check refuses it.
            self.assert_write(first, "DELETE", path, if_match=reviewed_tag, query={"leased_at": [first_start]})
            self.assertNotEqual(self.lease(port)["tag"], reviewed_tag)
            self.assertEqual(refused.status, 412)
            self.assertEqual(self.troll.registry_bytes(), replaced)
            await expect(dialog.locator("#dialog-status")).to_have_text(
                "The target is gone.")
            await expect(dialog.get_by_role("button", name="Release lease", exact=True)).to_be_disabled()
            await dialog.get_by_role("button", name="Cancel", exact=True).click()
            current = self.lease(port)
            self.assertEqual((current["purpose"], current["leased_at"]), ("Second lease", again["leased_at"]))

    async def test_a_replaced_lease_is_not_renewed_by_the_reviewed_start_time(self):
        reply = self.cli_json("lease", "--project", "mutation-replaced", "--purpose", "First lease",
                              "--for", "1h", "--bind", LOOPBACK)
        port, first_start = reply["port"], reply["leased_at"]
        path = f"/dashboard/api/v1/leases/{port}/renew"
        async with self.console_page() as page:
            writes = self.record_writes(page)
            await self.open_paused(page)
            dialog = await self.open_dialog(page, f"Renew lease on port {port}")
            await field(dialog, "duration").fill("3h")
            async with HeldWrite(page, self.troll.origin, path, "POST") as held:
                await dialog.get_by_role("button", name="Renew lease", exact=True).click()
                route = await held.route()
                first = await self.describe(route.request)
                again = self.replace_lease(port, first_start)
                replaced = self.troll.registry_bytes()
                async with page.expect_response(lambda reply: reply.request.method == "POST") as answer:
                    await route.continue_()
                refused = await answer.value
            self.assert_write(first, "POST", path, body={"leased_at": first_start, "duration": "3h"},
                              if_match=reply["tag"])
            self.assertEqual(refused.status, 412)
            self.assertEqual((await refused.json())["error"]["kind"], "Stale")
            self.assertEqual(self.troll.registry_bytes(), replaced)
            await expect(dialog.locator("#dialog-status")).to_have_text(
                "The target is gone.")
            await expect(dialog.get_by_role("button", name="Renew lease", exact=True)).to_be_disabled()
            await dialog.get_by_role("button", name="Cancel", exact=True).click()
            self.assertEqual(len(writes), 1)
            current = self.lease(port)
            self.assertEqual((current["purpose"], current["leased_at"], current["expires_at"]),
                             ("Second lease", again["leased_at"], again["expires_at"]))


class LiveSweepTests(LiveMutationCase):
    def reclaimable(self, project):
        reply = self.cli_json("lease", "--project", project, "--purpose", f"Sweep {project}",
                              "--pid", str(dead_pid()), "--bind", LOOPBACK)
        row = self.lease(reply["port"])
        self.assertEqual(row["state"], "reclaimable")
        return {"port": row["port"], "bind": row["bind"], "leased_at": row["leased_at"]}

    async def open_preview(self, page, count):
        dialog = await self.open_dialog(page, "Preview sweep", "Sweep leases")
        noun = "lease" if count == 1 else "leases"
        await expect(dialog.locator("#dialog-scope > p")).to_have_text(
            f"Would remove {count} {noun} · 0 overdue kept · 0 unknown kept")
        await expect(dialog.get_by_role("button", name="Run sweep", exact=True)).to_be_enabled()
        return dialog

    def identities(self):
        return [(row["port"], row["leased_at"]) for row in self.leases()]

    async def test_large_sweep_confirmation_uses_bounded_payload(self):
        async with self.console_page() as page:
            await self.open_paused(page)
            result = await page.evaluate("""() => {
                const removed = Array.from({length:1024}, (_,i) => ({
                    port:20000+i,bind:"127.0.0.1",leased_at:"2026-12-01T01:02:03Z"
                }));
                return sweepConfirmation({reviewedScope:{removed}, sweepTag:"sweep-abcdefabcdef1234"});
            }""")
            self.assertEqual(result, {"dry_run": False, "review_tag": "sweep-abcdefabcdef1234"})

    async def test_preview_cancel_confirm_removes_only_the_reviewed_identities(self):
        first, second = self.reclaimable("sweep-first"), self.reclaimable("sweep-second")
        before = self.troll.registry_bytes()
        async with self.console_page() as page:
            writes = []
            page.on("request", lambda request: request.method in WRITE_METHODS and writes.append(request))
            await self.open_paused(page)
            dialog = await self.open_preview(page, 2)
            await dialog.get_by_role("button", name="Cancel", exact=True).click()
            await expect(dialog).to_be_hidden()
            # A preview is a dry run: the registry file is unchanged.
            self.assertEqual([request.post_data_json for request in writes], [{"dry_run": True}])
            self.assertEqual(self.troll.registry_bytes(), before)

            dialog = await self.open_preview(page, 2)
            async with HeldWrite(page, self.troll.origin, SWEEP, "POST") as held:
                await dialog.get_by_role("button", name="Run sweep", exact=True).click()
                route = await held.route()
                sent = await self.describe(route.request)
                # After the reviewed list is sent: a new reclaimable lease, and one reviewed lease is gone.
                late = self.reclaimable("sweep-late")
                self.troll.cli("release", str(second["port"]), "--leased-at", second["leased_at"])
                async with page.expect_response(lambda reply: not is_dry_run(reply.request)
                                                and urlsplit(reply.url).path == SWEEP) as answer:
                    await route.continue_()
                swept = await answer.value
            self.assert_write(sent, "POST", SWEEP, body={"dry_run": False, "leases": [first, second]})
            self.assertEqual(swept.status, 200)
            result = await swept.json()
            self.assertEqual([(row["port"], row["leased_at"]) for row in result["removed"]],
                             [(first["port"], first["leased_at"])])
            self.assertEqual(result["kept"], [second])
            await expect(dialog).to_be_hidden()
            banner = page.locator("#action-result")
            await expect(banner).to_contain_text("Removed 1 lease")
            await expect(banner).to_contain_text(
                f"Skipped port {second['port']} on {LOOPBACK} · Leased at {second['leased_at']}")
            remaining = self.identities()
            self.assertNotIn((first["port"], first["leased_at"]), remaining)
            self.assertIn((late["port"], late["leased_at"]), remaining)
            self.assertEqual(self.lease(late["port"])["state"], "reclaimable")

    async def test_a_change_during_review_needs_a_fresh_confirmation(self):
        self.reclaimable("first")
        async with self.console_page() as page:
            writes = self.record_writes(page)
            await self.open_paused(page)
            dialog = await self.open_preview(page, 1)
            self.reclaimable("second")
            run = dialog.get_by_role("button", name="Run sweep", exact=True)
            review = dialog.get_by_role("button", name="Review updated details", exact=True)
            await run.click()
            await expect(review).to_be_enabled()
            async with HeldWrite(page, self.troll.origin, SWEEP, "POST", dry_run=True) as held:
                await review.click()
                route = await held.route()
                self.reclaimable("third")
                await route.continue_()
            await expect(dialog.locator("#dialog-scope > p")).to_contain_text("Would remove 3 leases")
            await expect(run).to_be_disabled()
            await review.click()
            await expect(run).to_be_enabled()
            self.assertEqual([r for r in writes if not is_dry_run(r)], [])

    async def test_a_changed_preview_requires_review_before_the_sweep(self):
        first = self.reclaimable("sweep-first")
        async with self.console_page() as page:
            writes = []
            page.on("request", lambda request: request.method in WRITE_METHODS and writes.append(request))
            await self.open_paused(page)
            dialog = await self.open_preview(page, 1)
            status = dialog.locator("#dialog-status")
            summary = dialog.locator("#dialog-scope > p")
            run = dialog.get_by_role("button", name="Run sweep", exact=True)
            review = dialog.get_by_role("button", name="Review updated details", exact=True)

            # Changed before Run sweep: the registry read before the preview check finds it.
            second = self.reclaimable("sweep-second")
            before = self.troll.registry_bytes()
            await run.click()
            await expect(status).to_have_text(CHANGED_SCOPE)
            await expect(summary).to_have_text("Would remove 2 leases · 0 overdue kept · 0 unknown kept")
            await expect(run).to_be_disabled()
            await review.click()
            await expect(status).to_have_text("Updated preview reviewed. Confirm to run the sweep.")
            self.assertEqual([request for request in writes if not is_dry_run(request)], [])
            self.assertEqual(self.troll.registry_bytes(), before)

            # Changed while the preview is checked again: the dry run's reply differs.
            async with HeldWrite(page, self.troll.origin, SWEEP, "POST", dry_run=True) as held:
                await run.click()
                route = await held.route()
                third = self.reclaimable("sweep-third")
                before = self.troll.registry_bytes()
                await route.continue_()
            await expect(status).to_have_text(
                "The sweep preview changed. Review the updated leases before running the sweep.")
            await expect(summary).to_have_text("Would remove 3 leases · 0 overdue kept · 0 unknown kept")
            await expect(run).to_be_disabled()
            self.assertEqual([request for request in writes if not is_dry_run(request)], [])
            self.assertEqual(self.troll.registry_bytes(), before)
            await review.click()
            await expect(status).to_have_text("Updated preview reviewed. Confirm to run the sweep.")
            # The dry run already included the third lease. A matching read needs no extra review.
            self.assertEqual([request for request in writes if not is_dry_run(request)], [])

            sent, code, _ = await self.submit(page, dialog, "Run sweep", "POST")
            self.assertEqual(code, 200)
            self.assert_write(sent, "POST", SWEEP, body={"dry_run": False, "leases": [first, second, third]})
            await self.expect_success(page, dialog, "Removed 3 leases")
            remaining = self.identities()
            for row in (first, second, third):
                self.assertNotIn((row["port"], row["leased_at"]), remaining)


class LiveGuardTests(LiveMutationCase):
    """Every write route refuses a request that differs from a valid one by one guard."""

    def setUp(self):
        super().setUp()
        self.troll.cli("zone", "add", "guard-zone", "--ports", "47970-47971", "--reason", "Guard zone")

    def solo(self):
        lease, = (row for row in self.leases() if row["project"] == LEASE_PROJECT)
        return lease

    def stack(self):
        rows = [row for row in self.leases() if row["project"] == STACK_PROJECT]
        return rows[0]["group"], rows[0]["group_tag"]

    def component(self):
        row, = (row for row in self.app(RELEASE_APP)["entries"] if row["component"] == RELEASE_COMPONENT)
        return row

    def writes(self):
        """Each route's valid request, built from the registry as it is when called.

        The order is one in which the valid requests can all succeed in turn.
        Each entry: label, method, path, body, the tag to send (or None),
        whether the handler requires `If-Match`, and the valid request's status.
        """
        app = f"/dashboard/api/v1/apps/{RELEASE_APP}"
        return [
            ("claim create", lambda: ("POST", CLAIMS, {
                "port": CLAIM_PORT + 40, "project": "guard-claim", "service": "Guard claim"}, None, False, CREATED)),
            ("claim edit", lambda: ("PATCH", f"{CLAIMS}/{CLAIM_PORT}", {"service": "Guard edit"},
                                    self.claim(CLAIM_PORT)["tag"], True, OK)),
            ("claim release", lambda: ("DELETE", f"{CLAIMS}/{CLAIM_PORT}", None,
                                       self.claim(CLAIM_PORT)["tag"], False, OK)),
            ("app reserve", lambda: ("POST", "/dashboard/api/v1/apps", {"app": "guard-app", "components": ["web"],
                                                              "pins": []}, None, False, CREATED)),
            ("app add", lambda: ("POST", f"{app}/components", {"components": ["extra"], "pins": []},
                                 None, False, CREATED)),
            ("app remove", lambda: ("DELETE", f"{app}/components/{RELEASE_COMPONENT}", None,
                                    self.component()["tag"], False, OK)),
            ("app release", lambda: ("DELETE", f"{app}?confirm={RELEASE_APP}", None,
                                     self.app(RELEASE_APP)["tag"], False, OK)),
            ("lease take", lambda: ("POST", "/dashboard/api/v1/leases", {"project": "guard-lease",
                                                               "purpose": "Guard lease"}, None, False, CREATED)),
            ("lease edit", lambda: ("PATCH", f"/dashboard/api/v1/leases/{self.solo()['port']}",
                                    {"purpose": "Guard edit"}, self.solo()["tag"], True, OK)),
            ("lease renew", lambda: ("POST", f"/dashboard/api/v1/leases/{self.solo()['port']}/renew",
                                     {"leased_at": self.solo()["leased_at"]}, None, False, OK)),
            ("lease release", lambda: (
                "DELETE", f"/dashboard/api/v1/leases/{self.solo()['port']}?leased_at={quote(self.solo()['leased_at'])}",
                None, self.solo()["tag"], False, OK)),
            ("stack take", lambda: ("POST", "/dashboard/api/v1/leases", {"project": "guard-stack", "purpose": "Guard stack",
                                                               "group": ["web", "api"]}, None, False, CREATED)),
            ("stack renew", lambda: ("POST", f"/dashboard/api/v1/lease-groups/{self.stack()[0]}/renew", {}, None,
                                     False, OK)),
            ("stack release", lambda: ("DELETE", f"/dashboard/api/v1/lease-groups/{self.stack()[0]}", None,
                                       self.stack()[1], False, OK)),
            ("zone add", lambda: ("POST", "/dashboard/api/v1/zones", {"label": "guard-new", "ports": ["47980"],
                                                            "enabled": True}, None, False, CREATED)),
            ("zone edit", lambda: ("PATCH", "/dashboard/api/v1/zones/guard-zone", {"ports": ["47970"]},
                                   self.zone("guard-zone")["tag"], True, OK)),
            ("zone disable", lambda: ("PATCH", "/dashboard/api/v1/zones/guard-zone", {"enabled": False},
                                      self.zone("guard-zone")["tag"], True, OK)),
            ("zone remove", lambda: ("DELETE", "/dashboard/api/v1/zones/guard-zone", None,
                                     self.zone("guard-zone")["tag"], False, OK)),
            ("sweep", lambda: ("POST", SWEEP, {"dry_run": False, "leases": []}, None, False, OK)),
        ]

    def send(self, method, path, body, *, token=True, origin=True, tag=None):
        headers = {}
        if token:
            headers["X-Troll-Token"] = self.troll.dashboard_token if token is True else token
        if origin:
            headers["Origin"] = self.troll.origin if origin is True else origin
        if tag is not None:
            headers["If-Match"] = tag
        return self.http(path, method=method, headers=headers, body=body)

    def test_refused_writes_leave_the_registry_unchanged_and_valid_ones_succeed(self):
        for label, build in self.writes():
            method, path, body, tag, tag_required, ok = build()
            variants = [
                ("missing token", {"token": False, "tag": tag}, 401, TOKEN_REQUIRED),
                ("rejected token", {"token": WRONG_TOKEN, "tag": tag}, 401, TOKEN_REQUIRED),
                ("missing Origin", {"origin": False, "tag": tag}, 403, "Origin is not allowed"),
                ("foreign Origin", {"origin": FOREIGN_ORIGIN, "tag": tag}, 403, "Origin is not allowed"),
            ]
            if tag_required:
                variants.append(("missing If-Match", {}, 428, "If-Match is required"))
            if tag is not None:
                variants.append(("stale If-Match", {"tag": STALE_TAG}, 412, None))
            for variant, options, expected, message in variants:
                with self.subTest(write=label, guard=variant):
                    before = self.troll.registry_bytes()
                    status, problem = self.send(method, path, body, **options)
                    self.assertEqual(status, expected)
                    if message is not None:
                        self.assertEqual(problem["error"]["message"], message)
                    self.assertEqual(self.troll.registry_bytes(), before)
            with self.subTest(write=label, guard="valid"):
                # Each refusal above differs from this request by one header.
                status, _ = self.send(method, path, body, tag=tag)
                self.assertEqual(status, ok)

    async def test_invalid_dashboard_token_prevents_initial_read(self):
        async def wrong_token(route):
            response = await route.fetch()
            html, count = re.subn(r'(<meta name="troll-token" content=")[0-9a-f]{64}', rf"\g<1>{WRONG_TOKEN}",
                                  await response.text())
            self.assertEqual(count, 1, "expected one console token meta element")
            await route.fulfill(response=response, body=html)

        before = self.troll.registry_bytes()
        async with self.console_page() as page:
            await page.route(f"{self.troll.origin}/?screen=console", wrong_token)
            writes = []
            page.on("request", lambda request: request.method in WRITE_METHODS and writes.append(request))
            async with page.expect_response(lambda r: r.url.endswith("/api/v1/snapshot")) as answer:
                await page.goto(self.troll.origin + "/?screen=console")
            self.assertEqual((await answer.value).status, 401)
            await expect(page.locator("#fetch-error-message")).to_contain_text(TOKEN_REQUIRED)
            await expect(page.locator("#claim-port")).to_be_disabled()
            self.assertEqual(writes, [])
            self.assertEqual(self.troll.registry_bytes(), before)

    async def test_a_rejected_write_disables_further_writes(self):
        # Reads now require the dashboard token too. Reject just the write
        # after the real initial read and the confirmation preflight succeed.
        async def reject_write(route):
            headers = await route.request.all_headers()
            self.assertTrue(headers.get("x-troll-token") == self.troll.dashboard_token)
            headers["x-troll-token"] = WRONG_TOKEN
            await route.continue_(headers=headers)

        before = self.troll.registry_bytes()
        async with self.console_page() as page:
            await self.open_paused(page)
            await page.route(f"{self.troll.origin}{CLAIMS}/{CLAIM_PORT}", reject_write)
            writes = self.record_writes(page)
            dialog = await self.open_dialog(page, f"Release {CLAIM_PROJECT} on port {CLAIM_PORT}")
            async with page.expect_response(lambda reply: reply.request.method == "DELETE") as answer:
                await dialog.get_by_role("button", name="Confirm removal", exact=True).click()
            refused = await answer.value
            self.assertEqual(refused.status, 401)
            await expect(dialog.locator("#dialog-error")).to_have_text(TOKEN_REQUIRED)
            await expect(dialog.locator("#dialog-access")).to_be_visible()
            await expect(dialog.get_by_role("button", name="Confirm removal", exact=True)).to_be_disabled()
            await dialog.get_by_role("button", name="Cancel", exact=True).click()
            await expect(page.locator("#rejected-token-message")).to_have_text(TOKEN_REQUIRED)
            await expect(page.get_by_role("button", name="Claim port", exact=True)).to_be_disabled()
            self.assertEqual(len(writes), 1)
            self.assertEqual(self.troll.registry_bytes(), before)
            self.assertEqual(self.claim(CLAIM_PORT)["service"], CLAIM_SERVICE)
