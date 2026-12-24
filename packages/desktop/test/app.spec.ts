import { spawn } from "node:child_process"
import { once } from "node:events"
import { existsSync, mkdtempSync } from "node:fs"
import { connect } from "node:net"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { createInterface } from "node:readline"
import { expect } from "@playwright/test"
// @ts-expect-error: a plain .mjs helper shared with the web flow runs
import { startDemo } from "../../web/ui-flows/demo.mjs"
import { appDir, electronBinary, environment, test } from "./electron-fixture.ts"

test("runs its own copy of the web app, with a local database, and opens offline", async ({
  desktop: { launch, close }
}) => {
  const demo = await startDemo()
  const profile = mkdtempSync(join(tmpdir(), "podlist-desktop-"))
  try {
    const app = await launch({ PODLIST_URL: demo.base, PODLIST_USER_DATA: profile })
    const page = await app.firstWindow()
    expect(page.url()).toMatch(/^app:\/\/podlist\//)
    const sidebar = page.getByRole("navigation", { name: "Library and lists" })
    // The first, cold launch builds the local database before the first View appears.
    await expect(page.getByRole("heading", { name: "New this week", level: 1 })).toBeVisible({
      timeout: 20_000
    })
    // Synced through the app's pass-through into SQLite on OPFS inside Electron.
    await expect(sidebar.getByRole("link", { name: /^Commute/ })).toBeVisible()

    // Exercise MCP in this existing launch; no extra Electron windows.
    expect(existsSync(join(profile, "mcp.sock"))).toBe(false)
    await sidebar.getByRole("link", { name: "Settings", exact: true }).click()
    await page.getByRole("tab", { name: "Appearance" }).click()
    const appearance = page.getByRole("combobox", { name: "Appearance" })
    const themeSource = () => app.evaluate(({ nativeTheme }) => nativeTheme.themeSource)
    await expect(appearance).toHaveValue("system")
    await appearance.selectOption("dark")
    await expect.poll(themeSource).toBe("dark")
    await expect
      .poll(() => page.evaluate(() => matchMedia("(prefers-color-scheme: dark)").matches))
      .toBe(true)
    await appearance.selectOption("light")
    await expect.poll(themeSource).toBe("light")
    await expect
      .poll(() => page.evaluate(() => matchMedia("(prefers-color-scheme: dark)").matches))
      .toBe(false)
    await appearance.selectOption("system")
    await expect.poll(themeSource).toBe("system")
    await page.getByRole("tab", { name: "Automation" }).click()
    const toggle = page.getByRole("checkbox", { name: "Enable MCP server" })
    await expect(toggle).not.toBeChecked()
    await expect(
      page.getByText(
        "Any app running as this user on this computer can then read the Library and control playback",
        { exact: true }
      )
    ).toBeVisible()
    await toggle.check()
    await expect(page.getByRole("button", { name: "Copy configuration" })).toBeVisible()
    const config = await page.evaluate(
      async () =>
        JSON.parse(
          (
            await (
              globalThis as {
                podlistApp?: { automation?: { status: () => Promise<{ configuration: string }> } }
              }
            ).podlistApp?.automation?.status()
          )?.configuration ?? "{}"
        ).mcpServers.podlist
    )
    expect(Object.keys(config).sort()).toEqual(["args", "command"])
    const socket = connect(config.args[1])
    socket.on("error", () => {})
    await once(socket, "connect")
    const lines = createInterface({ input: socket })
    const mcp = async (name: string, args: Record<string, unknown> = {}) => {
      const response = once(lines, "line")
      socket.write(
        `${JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { _meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} }, name, arguments: args } })}\n`
      )
      return JSON.parse((await response)[0]).result
    }
    expect((await mcp("list_playlists")).structuredContent.playlists).toEqual(
      expect.arrayContaining([expect.objectContaining({ name: "Commute" })])
    )
    const episodes = (await mcp("list_episodes", { playlist_id: "default" })).structuredContent
      .episodes
    const changed = await mcp("set_starred", { episode_ids: [episodes[0].id], starred: true })
    expect(changed.structuredContent.undo).toBe("Undo Star")
    await expect
      .poll(() =>
        app.evaluate(
          ({ Menu }) =>
            Menu.getApplicationMenu()?.items.find((item) => item.label === "Edit")?.submenu
              ?.items[0]?.label
        )
      )
      .toBe("Undo “Star”")
    await app.evaluate(({ Menu }) =>
      Menu.getApplicationMenu()
        ?.items.find((item) => item.label === "Edit")
        ?.submenu?.items[0]?.click()
    )
    await expect
      .poll(
        async () =>
          (await mcp("list_episodes", { playlist_id: "default" })).structuredContent.episodes[0]
            .starred
      )
      .toBe(episodes[0].starred)
    const closed = once(socket, "close")
    await toggle.uncheck()
    await closed
    expect(existsSync(join(profile, "mcp.sock"))).toBe(false)

    // A podcast link in the Inspector reopens its full Episode list.
    await sidebar.getByRole("link", { name: "Library", exact: true }).click()
    await page.getByRole("main").getByRole("link", { name: "Market Hours", exact: true }).click()
    const market = page.getByRole("grid", { name: "Market Hours Episodes" })
    const search = page.getByRole("searchbox", { name: "Search Episodes" })
    await search.fill("rice")
    await expect(market).toHaveAttribute("aria-rowcount", "1")
    await market.getByRole("link", { name: "Who sets the price of rice?", exact: true }).click()
    await page
      .getByRole("complementary", { name: "Episode Inspector" })
      .getByRole("link", { name: "Market Hours", exact: true })
      .click()
    await expect(search).toHaveValue("")
    await expect(market).toHaveAttribute("aria-rowcount", "6")

    // Audio streams directly from the podcast host.
    await sidebar.getByRole("link", { name: /^Default/ }).click()
    const player = page.getByRole("region", { name: "Now playing" })
    await page
      .getByRole("button", { name: /^Play .* from here$/ })
      .first()
      .click()
    await expect(player.getByRole("button", { name: "Pause", exact: true })).toBeVisible()
    const slider = player.getByRole("slider", { name: "Position" })
    const start = await slider.getAttribute("aria-valuetext")
    await expect
      .poll(() => slider.getAttribute("aria-valuetext"), { timeout: 5000 })
      .not.toBe(start)
    await close(app)

    // With the server gone, the app still opens, on the screen it was left on.
    demo.stop()
    const offline = await launch({ PODLIST_URL: demo.base, PODLIST_USER_DATA: profile })
    const again = await offline.firstWindow()
    // It reopens where it was left.
    await expect(again.getByRole("heading", { name: "Default", level: 1 })).toBeVisible()
    await expect(
      again
        .getByRole("navigation", { name: "Library and lists" })
        .getByRole("link", { name: /^Commute/ })
    ).toBeVisible()
    await expect(
      again.getByRole("status").filter({ hasText: "Can’t reach your PodList server" })
    ).toBeVisible()
    await close(offline)
  } finally {
    demo.stop()
  }
})

test("each server gets its own local database", async ({ desktop: { launch, close } }) => {
  const first = await startDemo()
  const second = await startDemo()
  const profile = mkdtempSync(join(tmpdir(), "podlist-desktop-"))
  const commuteLink = (page: import("@playwright/test").Page) =>
    page
      .getByRole("navigation", { name: "Library and lists" })
      .getByRole("link", { name: /^Commute/ })
  try {
    const app = await launch({ PODLIST_URL: first.base, PODLIST_USER_DATA: profile })
    await expect(commuteLink(await app.firstWindow())).toBeVisible()
    await close(app)
    // A different server starts from an empty local database, then syncs its own.
    second.stop()
    const other = await launch({ PODLIST_URL: second.base, PODLIST_USER_DATA: profile })
    const page = await other.firstWindow()
    await expect(
      page.getByRole("status").filter({ hasText: "Can’t reach your PodList server" })
    ).toBeVisible()
    await expect(commuteLink(page)).toHaveCount(0)
    await close(other)
  } finally {
    first.stop()
    second.stop()
  }
})

test("a second launch hands over to the open window", async ({ desktop: { launch, close } }) => {
  const demo = await startDemo()
  const profile = mkdtempSync(join(tmpdir(), "podlist-desktop-"))
  try {
    const first = await launch({ PODLIST_URL: demo.base, PODLIST_USER_DATA: profile })
    await (
      await first.firstWindow()
    )
      .getByRole("heading", { name: "New this week", level: 1 })
      .waitFor()
    const second = spawn(electronBinary, ["."], {
      cwd: appDir,
      env: environment({ PODLIST_URL: demo.base, PODLIST_USER_DATA: profile })
    })
    const code = await new Promise<number | null>((resolve) => second.once("exit", resolve))
    expect(code).toBe(0)
    expect(first.windows()).toHaveLength(1)
    await close(first)
  } finally {
    demo.stop()
  }
})

test("the File menu makes a Playlist or a View and adds podcasts", async ({
  desktop: { launch, close }
}) => {
  const demo = await startDemo()
  const profile = mkdtempSync(join(tmpdir(), "podlist-desktop-"))
  try {
    const app = await launch({ PODLIST_URL: demo.base, PODLIST_USER_DATA: profile })
    const page = await app.firstWindow()
    await expect(page.getByRole("heading", { name: "New this week", level: 1 })).toBeVisible()
    const choose = (label: string) =>
      app.evaluate(({ Menu }, label) => {
        const file = Menu.getApplicationMenu()?.items.find((item) => item.label === "File")
        file?.submenu?.items.find((item) => item.label === label)?.click()
      }, label)

    const shortcuts = await app.evaluate(({ Menu }) => {
      const file = Menu.getApplicationMenu()?.items.find(({ label }) => label === "File")
      return file?.submenu?.items.slice(0, 2).map(({ accelerator }) => accelerator)
    })
    expect(shortcuts).toEqual(["Shift+CmdOrCtrl+N", "CmdOrCtrl+N"])

    await choose("New Playlist…")
    await expect(page.getByRole("dialog", { name: "New Playlist" })).toBeVisible()
    await page.keyboard.press("Escape")

    await choose("New View")
    await expect(page.getByRole("heading", { name: "Edit View" })).toBeVisible()

    await choose("Add Podcasts…")
    await expect(page.getByRole("dialog", { name: "Add podcasts" })).toBeVisible()
    await page.keyboard.press("Escape")
    await expect(page.getByRole("heading", { name: "Library", level: 1 })).toBeVisible()
    // Again, from the Library itself.
    await choose("Add Podcasts…")
    await expect(page.getByRole("dialog", { name: "Add podcasts" })).toBeVisible()
    await close(app)
  } finally {
    demo.stop()
  }
})

test("right-click on a row shows its commands as a native menu", async ({
  desktop: { launch, close }
}) => {
  const demo = await startDemo()
  const profile = mkdtempSync(join(tmpdir(), "podlist-desktop-"))
  try {
    const app = await launch({ PODLIST_URL: demo.base, PODLIST_USER_DATA: profile })
    const page = await app.firstWindow()
    // Keep the menu instead of showing it, so the test can read and choose from it.
    await app.evaluate(({ Menu }) => {
      Menu.prototype.popup = function (this: Electron.Menu) {
        ;(globalThis as { shown?: Electron.Menu }).shown = this
      }
    })
    const shown = () =>
      app.evaluate(() =>
        (globalThis as { shown?: Electron.Menu }).shown?.items.map((item) => item.label)
      )
    await page
      .getByRole("navigation", { name: "Library and lists" })
      .getByRole("link", { name: /^Default/ })
      .click()
    const titles = () =>
      page
        .locator("main [role=row] [data-cell=title]")
        .evaluateAll((cells) => cells.map((cell) => cell.textContent ?? ""))
    await page.locator("main [role=row] [data-cell=title]").first().waitFor()
    const before = await titles()

    await page.locator('main [data-row="0"]').click({ button: "right" })
    await expect.poll(shown).toContain("Move to Bottom")
    expect(await shown()).toEqual(expect.arrayContaining(["Open in Browser", "Copy Link"]))
    await app.evaluate(() =>
      (globalThis as { shown?: Electron.Menu }).shown?.items
        .find((item) => item.label === "Move to Bottom")
        ?.click()
    )
    await expect.poll(titles).toEqual([...before.slice(1), before[0]])

    // A platform keyboard context menu resolves the focused row, even over its title link.
    await page.locator("main [role=row] [data-cell=title]").first().focus()
    await app.evaluate(({ BrowserWindow }) => {
      delete (globalThis as { shown?: Electron.Menu }).shown
      BrowserWindow.getAllWindows()[0]?.webContents.emit(
        "context-menu",
        {},
        {
          x: 0,
          y: 0,
          menuSourceType: "keyboard",
          isEditable: false,
          linkURL: "app://podlist/episodes/entry",
          selectionText: ""
        }
      )
    })
    await expect
      .poll(shown)
      .toEqual(expect.arrayContaining(["Move to Bottom", "Copy PodList Link"]))
    await close(app)
  } finally {
    demo.stop()
  }
})

test("downloads host audio without CORS while the server is unreachable", async ({
  desktop: { launch, close }
}) => {
  const demo = await startDemo()
  const profile = mkdtempSync(join(tmpdir(), "podlist-direct-download-"))
  const app = await launch({ PODLIST_URL: demo.base, PODLIST_USER_DATA: profile })
  try {
    const page = await app.firstWindow()
    await page.setViewportSize({ width: 1600, height: 1000 })
    const row = page.getByRole("row").filter({ hasText: "Joinery without screws" })
    await expect(row.getByRole("button", { name: "Download", exact: true })).toBeVisible()
    await page.route("app://podlist/api/**", (route) => route.abort())
    await row.getByRole("button", { name: "Download", exact: true }).click()
    await expect(row.getByRole("button", { name: "Downloaded", exact: true })).toBeVisible()
    // A web renderer still rejects CORS-less host fetches; only our private route bypasses CORS.
    const result = await page.evaluate(async (fixtures) => {
      try {
        await fetch(`${fixtures}/audio/slow-build/0.mp3`)
        return true
      } catch {
        return false
      }
    }, demo.fixtures)
    expect(result).toBe(false)
    expect(
      await page.evaluate(
        async () =>
          (await fetch("app://podlist/audio-download?url=file%3A%2F%2F%2Fetc%2Fhosts")).status
      )
    ).toBe(400)
  } finally {
    await close(app)
    demo.stop()
  }
})

test("row backgrounds offer row commands while fields, selected text and links keep native menus (BROWSER-06)", async ({
  desktop: { launch, close }
}) => {
  const demo = await startDemo()
  const profile = mkdtempSync(join(tmpdir(), "podlist-row-menu-"))
  const app = await launch({ PODLIST_URL: demo.base, PODLIST_USER_DATA: profile })
  try {
    const page = await app.firstWindow()
    const row = page.locator("main [data-row-menu]").first()
    await expect(row).toBeVisible()
    const bounds = await row.boundingBox()
    if (!bounds) throw new Error("No row bounds")
    const point = { x: bounds.x + 2, y: bounds.y + bounds.height / 2 }
    await app.evaluate(({ Menu }) => {
      Menu.prototype.popup = function (this: Electron.Menu) {
        ;(globalThis as { rowMenuShown?: Electron.Menu }).rowMenuShown = this
      }
    })
    for (const scenario of [
      { isEditable: true, selectionText: "", linkURL: "", expected: "Paste" },
      { isEditable: false, selectionText: "Episode text", linkURL: "", expected: "Copy" },
      {
        isEditable: false,
        selectionText: "",
        linkURL: "https://example.com/episode",
        expected: "Open Link in Browser"
      },
      { isEditable: false, selectionText: "", linkURL: "", expected: "Play Now" }
    ]) {
      await app.evaluate(
        ({ BrowserWindow }, { point, scenario }) => {
          delete (globalThis as { rowMenuShown?: Electron.Menu }).rowMenuShown
          BrowserWindow.getAllWindows()[0]?.webContents.emit(
            "context-menu",
            {},
            {
              ...point,
              ...scenario,
              misspelledWord: "",
              dictionarySuggestions: [],
              editFlags: {
                canCut: true,
                canCopy: true,
                canPaste: true,
                canUndo: true,
                canRedo: true
              }
            }
          )
        },
        { point, scenario }
      )
      const labels = () =>
        app.evaluate(() =>
          (globalThis as { rowMenuShown?: Electron.Menu }).rowMenuShown?.items.map(
            (item) => item.label
          )
        )
      await expect.poll(labels).toContain(scenario.expected)
      if (scenario.expected !== "Play Now") expect(await labels()).not.toContain("Play Now")
    }
  } finally {
    await close(app)
    demo.stop()
  }
})
