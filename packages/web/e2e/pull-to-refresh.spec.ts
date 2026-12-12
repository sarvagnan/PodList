import { type BrowserContext, expect, type Page, test } from "@playwright/test"
// @ts-expect-error: shared demo server fixture
import { startDemo } from "../ui-flows/demo.mjs"

test.use({ viewport: { width: 390, height: 700 }, hasTouch: true, isMobile: true })

async function touchPull(context: BrowserContext, page: Page, x: number, y: number) {
  const cdp = await context.newCDPSession(page)
  return {
    async move(distances: number[]) {
      await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ x, y }] })
      for (const distance of distances) {
        await cdp.send("Input.dispatchTouchEvent", {
          type: "touchMove",
          touchPoints: [{ x, y: y + distance }]
        })
      }
    },
    release: () => cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] })
  }
}

const fullPull = [4, 8, 14, 25, 42, 60, 80, 100]
const feedRequest = "**/api/subscriptions/*/refresh"

test("a touch pull refreshes the feeds once and shows the result on a phone", async ({
  page,
  context
}) => {
  const demo: { base: string; stop: () => void } = await startDemo()
  const held = Promise.withResolvers<void>()
  try {
    let requests = 0
    await page.route(feedRequest, async (route) => {
      requests++
      await held.promise
      await route.continue()
    })
    await page.goto(`${demo.base}/library`)
    await expect(page.getByRole("link", { name: "Deep Field", exact: true })).toBeVisible()
    await expect(page.locator("html")).toHaveCSS("overscroll-behavior-y", "contain")
    const pull = await touchPull(context, page, 100, 180)
    const indicator = page.locator("[data-pull-indicator]")
    await pull.move(fullPull)
    await expect(page.locator("[data-pull-indicator][data-armed]")).toBeVisible()
    expect(requests).toBe(0)
    await pull.release()

    await expect(page.getByRole("button", { name: "Cancel Feed Refresh" })).toBeVisible()
    await expect.poll(() => requests).toBe(1)
    await pull.move(fullPull)
    await expect(indicator).toBeHidden()
    await pull.release()
    held.resolve()
    await expect(
      page.getByRole("status").filter({ hasText: /All feeds were checked/ })
    ).toBeVisible()
    expect(requests).toBe(3)
    await expect(page).toHaveURL(/\/library\/?$/)
  } finally {
    held.resolve()
    await page.unrouteAll({ behavior: "wait" })
    demo.stop()
  }
})

test("a short pull and a pull starting below the top do not refresh", async ({ page, context }) => {
  const demo: { base: string; stop: () => void } = await startDemo({ large: true })
  try {
    let requests = 0
    await page.route(feedRequest, async (route) => {
      requests++
      await route.continue()
    })
    await page.goto(`${demo.base}/views/short`)
    await expect(page.getByRole("link", { name: /^Long Episode \d+$/ }).first()).toBeVisible()
    const pull = await touchPull(context, page, 100, 240)
    const indicator = page.locator("[data-pull-indicator]")
    await pull.move([4, 8, 14, 25, 37])
    await expect(indicator).toBeVisible()
    await expect(indicator).not.toHaveAttribute("data-armed")
    await pull.release()
    await expect(indicator).toBeHidden()

    await page.evaluate(() => window.scrollTo(0, 65))
    await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(65)
    await pull.move(fullPull)
    await expect(indicator).toBeHidden()
    await pull.release()
    await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(0)
    await expect(page.getByRole("button", { name: "Cancel Feed Refresh" })).toHaveCount(0)
    expect(requests).toBe(0)
  } finally {
    await page.unrouteAll({ behavior: "wait" })
    demo.stop()
  }
})

test("a pull on the empty page below a short list also counts", async ({ page, context }) => {
  const demo: { base: string; stop: () => void } = await startDemo()
  try {
    await page.goto(`${demo.base}/library`)
    await expect(page.getByRole("link", { name: "Deep Field", exact: true })).toBeVisible()
    const list = await page.locator("[data-pull-to-refresh]").boundingBox()
    if (!list) throw new Error("The Podcasts list has no box")
    const indicator = page.locator("[data-pull-indicator]")
    const below = await touchPull(context, page, 100, list.y + list.height + 30)
    await below.move(fullPull)
    await expect(indicator).toHaveAttribute("data-armed")
    await below.move([4, 8, 14, 25, 42, 20])
    await expect(indicator).toBeHidden()
    await below.release()
  } finally {
    demo.stop()
  }
})

test("dragging a zoomed page pans it and does not refresh", async ({ page, context }) => {
  const demo: { base: string; stop: () => void } = await startDemo()
  try {
    await page.goto(`${demo.base}/library`)
    await expect(page.getByRole("link", { name: "Deep Field", exact: true })).toBeVisible()
    const cdp = await context.newCDPSession(page)
    await cdp.send("Emulation.setPageScaleFactor", { pageScaleFactor: 2 })
    const pageTop = () => page.evaluate(() => Math.round(window.visualViewport?.pageTop ?? 0))
    const pan = await touchPull(context, page, 100, 250)
    await pan.move([-10, -40, -80, -110])
    await pan.release()
    // Let the pan's momentum end; a touch before that only stops it.
    await page.waitForTimeout(500)
    const panned = await pageTop()
    expect(panned).toBeGreaterThan(60)
    expect(await page.evaluate(() => document.scrollingElement?.scrollTop)).toBe(0)

    const drag = await touchPull(context, page, 100, 100)
    await drag.move(fullPull)
    await expect(page.locator("[data-pull-indicator]")).toBeHidden()
    await expect.poll(pageTop).toBeLessThan(panned)
    await drag.release()
  } finally {
    demo.stop()
  }
})
