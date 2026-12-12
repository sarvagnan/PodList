import { expect, test } from "@playwright/test"
// @ts-expect-error: shared demo server fixture
import { startDemo } from "../ui-flows/demo.mjs"

test.use({ viewport: { width: 390, height: 700 }, hasTouch: true, isMobile: true })

test("a touch swipe uses the saved action and changes only the Episode swiped", async ({
  page,
  context
}) => {
  const demo: { base: string; stop: () => void } = await startDemo()
  try {
    await page.goto(`${demo.base}/settings`)
    const right = page.getByRole("combobox", { name: "Swipe right" })
    const left = page.getByRole("combobox", { name: "Swipe left" })
    await expect(right).toHaveValue("play")
    await expect(left).toHaveValue("star")
    await right.selectOption("star")
    await left.selectOption("none")
    await page.reload()
    await expect(right).toHaveValue("star")
    await expect(left).toHaveValue("none")
    await expect(right.getByRole("option", { name: "Download", exact: true })).toHaveCount(0)

    await page.goto(`${demo.base}/views/short`)
    const rows = page.locator("[data-episode-swipe-row]")
    const row = rows.filter({ hasNot: page.getByLabel("Starred", { exact: true }) }).first()
    const title = row.locator("[data-cell=title]")
    await expect(title).toBeVisible()
    const name = (await title.textContent()) ?? ""
    const episode = rows.filter({ has: page.getByRole("link", { name, exact: true }) })
    const before = await rows.getByLabel("Starred", { exact: true }).count()
    const box = (await title.boundingBox())!
    const x = Math.round(box.x + 18)
    const y = Math.round(box.y + box.height / 2)
    const cdp = await context.newCDPSession(page)
    const point = (type: "touchStart" | "touchMove", dx: number, dy = 0) =>
      cdp.send("Input.dispatchTouchEvent", { type, touchPoints: [{ x: x + dx, y: y + dy }] })
    const release = () =>
      cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] })

    await point("touchStart", 0)
    for (const dx of [4, 9, 18, 42, 74, 110]) await point("touchMove", dx)
    await expect(page.locator("[data-episode-swipe-hint][data-armed]")).toHaveText("Star")
    await release()
    await expect(episode.getByLabel("Starred", { exact: true })).toBeVisible()
    await expect(rows.getByLabel("Starred", { exact: true })).toHaveCount(before + 1)
    await expect(page).toHaveURL(/\/views\/short$/)
    await page.getByRole("button", { name: "Undo", exact: true }).click()
    await expect(rows.getByLabel("Starred", { exact: true })).toHaveCount(before)

    const beforeScroll = await page.evaluate(() => scrollY)
    await point("touchStart", 0)
    for (const dy of [-12, -36, -70, -105]) await point("touchMove", 0, dy)
    await release()
    await expect.poll(() => page.evaluate(() => scrollY)).toBeGreaterThan(beforeScroll)
    await expect(page.locator("[data-episode-swipe-hint]")).toHaveCount(0)
  } finally {
    demo.stop()
  }
})
