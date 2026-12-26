"""Browser display preferences and the existing masthead controls."""

import re

from playwright.async_api import expect

from test_console import CLAIM_PATH, SNAPSHOT, ConsoleTestCase


KEY = "troll.console.theme"
THEMES = ("slate", "graphite", "harbor", "daylight", "meridian", "parchment")


class ThemeTests(ConsoleTestCase):
    async def assert_theme(self, page, choice, scheme=None):
        await expect(page.get_by_label("Theme", exact=True)).to_have_value(choice)
        root = page.locator("html")
        if choice == "system":
            self.assertIsNone(await root.get_attribute("data-theme"))
        else:
            await expect(root).to_have_attribute("data-theme", choice)
        if scheme:
            self.assertEqual(await root.evaluate("node => getComputedStyle(node).colorScheme"), scheme)

    async def test_choices_reload_system_and_context_isolation(self):
        async with self.console_page() as page:
            await page.emulate_media(color_scheme="light")
            await self.load_console(page)
            picker = page.get_by_label("Theme", exact=True)
            await self.assert_theme(page, "system", "light")
            self.assertEqual(await picker.locator("option").all_text_contents(),
                             ["System", "Slate", "Graphite", "Harbor", "Daylight", "Meridian", "Parchment"])
            await page.emulate_media(color_scheme="dark")
            await self.assert_theme(page, "system", "dark")
            await picker.focus()
            await picker.press("End")
            await self.assert_theme(page, "parchment", "light")
            await picker.press("Home")
            await self.assert_theme(page, "system", "dark")
            for theme in THEMES:
                await picker.select_option(theme)
                await self.assert_theme(page, theme)
                self.assertEqual(await page.evaluate("key => localStorage.getItem(key)", KEY), theme)
            await page.reload()
            await self.assert_theme(page, "parchment", "light")
            await page.emulate_media(color_scheme="light")
            await page.emulate_media(color_scheme="dark")
            await self.assert_theme(page, "parchment", "light")
            async with self.console_page() as other:
                await other.emulate_media(color_scheme="light")
                await self.load_console(other)
                await self.assert_theme(other, "system", "light")
            await picker.select_option("system")
            await self.assert_theme(page, "system", "dark")
            self.assertIsNone(await page.evaluate("key => localStorage.getItem(key)", KEY))
            await page.emulate_media(color_scheme="light")
            await self.assert_theme(page, "system", "light")

    async def test_unknown_value_is_system(self):
        async with self.console_page() as page:
            await page.add_init_script(f'localStorage.setItem("{KEY}", "unknown-palette")')
            await page.emulate_media(color_scheme="dark")
            await self.load_console(page)
            await self.assert_theme(page, "system", "dark")

    async def test_denied_read_still_allows_changes_and_controls(self):
        async with self.console_page() as page:
            await page.add_init_script("""(() => {
                Storage.prototype.getItem = function() { throw new DOMException('denied', 'SecurityError'); };
            })();""")
            await page.emulate_media(color_scheme="light")
            await self.load_console(page)
            await self.assert_theme(page, "system", "light")
            await page.get_by_label("Theme", exact=True).select_option("harbor")
            await self.assert_theme(page, "harbor", "dark")
            await self.check_controls(page)

    async def test_denied_write_and_remove_keep_selection_in_memory(self):
        async with self.console_page() as page:
            await page.add_init_script("""(() => {
                Storage.prototype.setItem = function() { throw new DOMException('denied', 'SecurityError'); };
                Storage.prototype.removeItem = function() { throw new DOMException('denied', 'SecurityError'); };
            })();""")
            await page.emulate_media(color_scheme="light")
            await self.load_console(page)
            await page.get_by_label("Theme", exact=True).select_option("graphite")
            await self.assert_theme(page, "graphite", "dark")
            await page.emulate_media(color_scheme="dark")
            await self.assert_theme(page, "graphite", "dark")
            await page.get_by_label("Theme", exact=True).select_option("system")
            await self.assert_theme(page, "system", "dark")
            await page.get_by_label("Theme", exact=True).select_option("meridian")
            await page.reload()
            await self.assert_theme(page, "system", "dark")
            await self.check_controls(page)

    async def test_denied_storage_getter_does_not_block_startup(self):
        async with self.console_page() as page:
            await page.add_init_script("""(() => {
                Object.defineProperty(window, 'localStorage', {get() { throw new DOMException('denied', 'SecurityError'); }});
            })();""")
            await self.load_console(page)
            await self.assert_theme(page, "system")
            await page.get_by_label("Theme", exact=True).select_option("slate")
            await self.assert_theme(page, "slate", "dark")
            await self.check_controls(page)

    async def check_controls(self, page):
        await page.get_by_role("button", name="Pause refresh").click()
        await expect(page.get_by_role("button", name="Resume refresh")).to_be_visible()
        timestamp = page.locator("#last-refresh")
        await expect(timestamp).to_have_attribute("datetime", re.compile(r"\S+"))
        previous = await timestamp.inner_text()
        # The displayed time has second precision. Move the clock past it deterministically.
        refresh_time = await timestamp.evaluate("node => new Date(Date.parse(node.dateTime) + 1000).toISOString()")
        await page.clock.set_fixed_time(refresh_time)
        async with page.expect_request(self.troll.origin + SNAPSHOT) as read:
            await page.get_by_role("button", name="Refresh now").click()
        self.assertEqual((await read.value).method, "GET")
        await expect(timestamp).to_have_attribute("datetime", refresh_time)
        await expect(timestamp).not_to_have_text(previous)
        await page.get_by_role("button", name="Resume refresh").click()
        await expect(page.get_by_role("button", name="Pause refresh")).to_be_visible()
        dialog = await self.open_release(page)

        async def reject(route):
            await route.fulfill(status=401, json={"error": {"message": "Fixture token rejected"}})

        await page.route(self.troll.origin + CLAIM_PATH, reject)
        await dialog.get_by_role("button", name="Confirm removal").click()
        await expect(dialog.locator("#dialog-error")).to_contain_text("Fixture token rejected")
        await dialog.get_by_role("button", name="Cancel").click()
        await expect(page.locator("#rejected-token-message")).to_contain_text("Fixture token rejected")
        await expect(page.locator("#claim-port")).to_be_disabled()
