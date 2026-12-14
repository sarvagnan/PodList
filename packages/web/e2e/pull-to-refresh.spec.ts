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
const feedRequest = /\/api\/subscriptions\/[^/]+\/refresh(\?.*)?$/

for (const width of [390, 1440]) {
  test(`Reduce Motion keeps the list still and names the touch threshold at ${width}px`, async ({
    page,
    context
  }) => {
    const demo: { base: string; stop: () => void } = await startDemo()
    try {
      await page.emulateMedia({ reducedMotion: "reduce" })
      await page.setViewportSize({ width, height: 740 })
      await page.goto(`${demo.base}/library`)
      await page.getByRole("link", { name: "Deep Field", exact: true }).click()
      const rows = page.locator("[data-pull-content]")
      await expect(rows.locator('[data-row="0"]')).toBeVisible()
      const before = (await rows.boundingBox())!
      const cue = page.locator("[data-pull-indicator]")
      const pull = await touchPull(context, page, before.x + 30, before.y + 50)
      await pull.move([4, 8, 14, 25, 42, 60])
      await expect(cue.getByText("Keep pulling")).toBeInViewport()
      await expect(cue.getByText("Release to refresh")).toBeHidden()
      expect((await rows.boundingBox())!.y).toBe(before.y)
      const position = await cue.boundingBox()
      await pull.release()
      await expect(cue).toBeHidden()
      await pull.move(fullPull)
      await expect(cue.getByText("Release to refresh")).toBeInViewport()
      await expect(cue.getByText("Keep pulling")).toBeHidden()
      expect(await cue.boundingBox()).toEqual(position)
      expect((await rows.boundingBox())!.y).toBe(before.y)
      await pull.release()
      await expect(cue).toBeHidden()
      await expect(
        page.getByRole("status").filter({ hasText: "Deep Field is up to date" })
      ).toBeVisible()
    } finally {
      demo.stop()
    }
  })
}

for (const width of [390, 1440]) {
  test(`refresh feedback stays in view at the bottom of the Library at ${width}px`, async ({
    page
  }) => {
    const demo: { base: string; stop: () => void } = await startDemo()
    const held = Promise.withResolvers<void>()
    try {
      await page.setViewportSize({ width, height: 700 })
      await page.route("**/api/reads/subscriptions?*", async (route) => {
        const response = await route.fetch()
        const result = await response.json()
        const rows = Array.from({ length: 29 }, (_, index) => ({
          ...result.items[0],
          id: `extra-${index}`,
          title: `Podcast ${String(index + 1).padStart(2, "0")}`
        }))
        const items = [...result.items, ...rows].sort((a, b) => a.title.localeCompare(b.title))
        await route.fulfill({ response, json: { ...result, items, total: items.length } })
      })
      await page.route(feedRequest, async (route) => {
        await held.promise
        await route.fulfill({ json: { _tag: "NotModified" } })
      })
      await page.goto(`${demo.base}/library`)
      await page.getByRole("button", { name: "Refresh Slow Build" }).click()
      expect(
        await page.evaluate(
          () => document.querySelector("[data-list-scroll]")?.scrollTop ?? scrollY
        )
      ).toBeGreaterThan(1000)
      const region = page.getByRole("region", { name: "Notifications" })
      await expect(region.getByRole("status")).toHaveText("Refreshing Slow Build…")
      await expect(region.getByRole("status")).toBeInViewport()
      await expect(region.getByRole("button", { name: "Cancel Feed Refresh" })).toBeInViewport()
      held.resolve()
      await expect(region.getByRole("status")).toHaveText("Slow Build is up to date.")
      await expect(region.getByRole("status")).toBeInViewport()
    } finally {
      held.resolve()
      await page.unrouteAll({ behavior: "wait" })
      demo.stop()
    }
  })
}

test("a Subscription pull shows its indicator above expanded Settings on a phone", async ({
  page,
  context
}) => {
  const demo: { base: string; stop: () => void } = await startDemo()
  try {
    await page.goto(`${demo.base}/library`)
    await page.getByRole("link", { name: "Deep Field", exact: true }).click()
    await page.getByRole("button", { name: /Settings for this podcast/ }).click()
    await page.evaluate(() => window.scrollTo(0, 0))
    await expect(page.locator("[data-pull-content]")).not.toBeInViewport()
    const pull = await touchPull(context, page, 30, 200)
    await pull.move(fullPull)
    await expect(page.locator("[data-pull-indicator][data-armed]")).toBeInViewport()
    const request = page.waitForRequest(
      (request) => request.method() === "POST" && feedRequest.test(request.url())
    )
    await pull.release()
    const id = new URL(page.url()).pathname.split("/").at(-1)
    expect((await request).url()).toBe(`${demo.base}/api/subscriptions/${id}/refresh?force=true`)
  } finally {
    demo.stop()
  }
})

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
    const list = page.locator("[data-pull-content]")
    const beforePull = (await list.boundingBox())!.y
    await pull.move(fullPull)
    await expect(page.locator("[data-pull-indicator][data-armed]")).toBeVisible()
    expect((await list.boundingBox())!.y).toBeGreaterThan(beforePull + 35)
    expect(requests).toBe(0)
    await pull.release()

    await expect(page.getByRole("button", { name: "Cancel Feed Refresh" })).toBeVisible()
    await expect(page.getByRole("button", { name: "Refresh Deep Field" })).toBeDisabled()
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

async function wheelSamples(page: Page, samples: number[]) {
  await page.locator("[data-pull-content]").evaluate((element, distances) => {
    for (const deltaY of distances) {
      const event = new WheelEvent("wheel", { deltaY, bubbles: true })
      Object.defineProperty(event, "wheelDeltaY", { value: -3 * deltaY })
      element.dispatchEvent(event)
    }
  }, samples)
}

test.describe("wide browser", () => {
  test.use({ viewport: { width: 1440, height: 800 }, isMobile: false })

  test("a reduced-motion trackpad pull refreshes without waiting for release", async ({ page }) => {
    const demo: { base: string; stop: () => void } = await startDemo()
    try {
      await page.emulateMedia({ reducedMotion: "reduce" })
      await page.goto(`${demo.base}/library`)
      await expect(page.getByRole("link", { name: "Deep Field", exact: true })).toBeVisible()
      const rows = page.locator("[data-pull-content]")
      const before = await rows.boundingBox()
      await wheelSamples(page, [-21, -23])
      await expect(page.getByText("Keep pulling")).toBeInViewport()
      expect(await rows.boundingBox()).toEqual(before)
      const request = page.waitForRequest(feedRequest)
      await wheelSamples(page, [-21, -23, -25, -31])
      await request
      await expect(page.locator("[data-pull-indicator]")).toBeHidden()
    } finally {
      demo.stop()
    }
  })

  test("only the list scrolls and pulls, and wheel notches don't refresh", async ({
    page,
    context
  }) => {
    const demo: { base: string; stop: () => void } = await startDemo({ large: true })
    try {
      const requests: string[] = []
      await page.route(feedRequest, (route) => {
        requests.push(route.request().url().slice(demo.base.length))
        return route.continue()
      })
      await page.goto(`${demo.base}/views/short`)
      const list = page.locator("[data-list-scroll]")
      const grid = page.getByRole("grid")
      const sidebar = page.getByRole("navigation", { name: "Library and lists" })
      const panel = page.getByRole("complementary", { name: "Up next" })
      const player = page.getByLabel("Now playing", { exact: true })
      const fixed = () =>
        Promise.all([sidebar.boundingBox(), panel.boundingBox(), player.boundingBox()])
      await expect(player).toBeVisible()
      await expect(grid.getByRole("row").first()).toBeVisible()
      const boxes = await fixed()
      expect(boxes.every(Boolean)).toBe(true)
      const gridTop = (await grid.boundingBox())!.y
      await grid.getByRole("row").first().hover()
      await page.mouse.wheel(0, 290)
      await expect.poll(() => list.evaluate((el) => el.scrollTop)).toBeGreaterThan(200)
      expect((await grid.boundingBox())!.y).toBeLessThan(gridTop - 200)
      expect(await fixed()).toEqual(boxes)
      expect(await page.evaluate(() => scrollY)).toBe(0)

      const indicator = page.locator("[data-pull-indicator]")
      const listBox = (await list.boundingBox())!
      const pull = await touchPull(context, page, listBox.x + 70, listBox.y + 270)
      await pull.move(fullPull)
      await expect(indicator).toBeHidden()
      await pull.release()
      await list.evaluate((el) => el.scrollTo(0, 0))
      await expect.poll(() => list.evaluate((el) => el.scrollTop)).toBe(0)
      // Mouse-wheel notches can match the same ratio as a trackpad.
      await wheelSamples(page, [-40, -40, -40])
      await expect(indicator).toBeHidden()
      expect(requests).toEqual([])

      const checkbox = grid.getByRole("checkbox").first()
      await checkbox.check()
      await pull.move(fullPull)
      await expect(indicator).toBeHidden()
      await pull.release()
      expect(requests).toEqual([])
      await checkbox.uncheck()
      await list.evaluate((el) => el.scrollTo(0, 0))

      const header = (await page.locator("main header").boundingBox())!
      const beforePull = (await grid.boundingBox())!.y
      await pull.move(fullPull)
      await expect(indicator).toHaveAttribute("data-armed")
      expect((await grid.boundingBox())!.y).toBeGreaterThan(beforePull + 35)
      expect(await page.locator("main header").boundingBox()).toEqual(header)
      expect(await fixed()).toEqual(boxes)
      expect(await page.evaluate(() => scrollY)).toBe(0)
      // The touch release refreshes all feeds. A trackpad-shaped pull does too.
      await pull.release()
      await expect.poll(() => requests.length).toBe(4)
      await expect(page.getByRole("button", { name: "Cancel Feed Refresh" })).toHaveCount(0)
      const beforeWheel = (await grid.boundingBox())!.y
      await wheelSamples(page, [-21, -23])
      await expect(indicator).toBeVisible()
      expect((await grid.boundingBox())!.y).toBeGreaterThan(beforeWheel + 15)
      await wheelSamples(page, [-25, -31])
      await expect.poll(() => requests.length).toBe(8)
      expect(requests.every((url) => url.endsWith("/refresh"))).toBe(true)
    } finally {
      await page.unrouteAll({ behavior: "wait" })
      demo.stop()
    }
  })

  test("Library row Refresh requests only that podcast and blocks an all-feeds pull", async ({
    page,
    context
  }) => {
    const demo: { base: string; stop: () => void } = await startDemo()
    const held = Promise.withResolvers<void>()
    try {
      const requests: string[] = []
      await page.route(feedRequest, async (route) => {
        expect(route.request().method()).toBe("POST")
        requests.push(route.request().url().slice(demo.base.length))
        await held.promise
        await route.fulfill({ json: { _tag: "Updated", added: 2, changed: 0 } })
      })
      await page.goto(`${demo.base}/library`)
      const url = await page
        .getByRole("link", { name: "Deep Field", exact: true })
        .getAttribute("href")
      const request = `/api/subscriptions/${url?.split("/").at(-1)}/refresh?force=true`
      await page.getByRole("button", { name: "Refresh Deep Field" }).click()
      await expect.poll(() => requests).toEqual([request])
      await expect(page.getByRole("button", { name: "Refresh Market Hours" })).toBeDisabled()
      const pull = await touchPull(context, page, 300, 290)
      await pull.move(fullPull)
      await expect(page.locator("[data-pull-indicator]")).toBeHidden()
      await pull.release()
      held.resolve()
      await expect(
        page.getByRole("status").filter({ hasText: "2 new Episodes in Deep Field" })
      ).toBeVisible()
      expect(requests).toEqual([request])
    } finally {
      held.resolve()
      await page.unrouteAll({ behavior: "wait" })
      demo.stop()
    }
  })

  test("Subscription pull and Refresh each request only that podcast", async ({
    page,
    context
  }) => {
    const demo: { base: string; stop: () => void } = await startDemo()
    try {
      const requests: string[] = []
      await page.route(feedRequest, (route) => {
        expect(route.request().method()).toBe("POST")
        requests.push(route.request().url().slice(demo.base.length))
        return route.continue()
      })
      await page.goto(`${demo.base}/library`)
      await page.getByRole("link", { name: "Deep Field", exact: true }).click()
      await expect(page.getByRole("grid", { name: "Deep Field Episodes" })).toBeVisible()
      const id = new URL(page.url()).pathname.split("/").at(-1)
      const request = `/api/subscriptions/${id}/refresh?force=true`
      const box = (await page.locator("[data-list-scroll]").boundingBox())!
      const pull = await touchPull(context, page, box.x + 12, box.y + 110)
      await pull.move(fullPull)
      await expect(page.locator("[data-pull-indicator]")).toHaveAttribute("data-armed")
      await pull.release()
      await expect(
        page.getByRole("status").filter({ hasText: "Deep Field is up to date" })
      ).toBeVisible()
      expect(requests).toEqual([request])
      await page.getByRole("button", { name: "Refresh", exact: true }).click()
      await expect.poll(() => requests).toEqual([request, request])
    } finally {
      await page.unrouteAll({ behavior: "wait" })
      demo.stop()
    }
  })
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

test("a checked podcast retries only the failed Library sync", async ({ page }) => {
  const demo: { base: string; stop: () => void } = await startDemo()
  try {
    let checks = 0
    let failSync = false
    await page.route(feedRequest, async (route) => {
      checks++
      failSync = true
      await route.fulfill({ json: { _tag: "Updated", added: 2, changed: 0 } })
    })
    await page.route("**/api/sync/pull?**", (route) =>
      failSync ? route.fulfill({ status: 503 }) : route.continue()
    )
    await page.goto(`${demo.base}/library`)
    await page.getByRole("button", { name: "Refresh Deep Field" }).click()
    const feedback = page.locator("[data-feedback-region]")
    await expect(feedback.getByRole("alert")).toContainText(
      "Feed checked, but the Library couldn’t sync"
    )
    failSync = false
    await feedback.getByRole("button", { name: "Retry" }).click()
    await expect(feedback.getByRole("status")).toContainText("2 new Episodes in Deep Field")
    expect(checks).toBe(1)
  } finally {
    await page.unrouteAll({ behavior: "wait" })
    demo.stop()
  }
})
