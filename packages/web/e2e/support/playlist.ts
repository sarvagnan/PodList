import type { Page } from "@playwright/test"

export const titles = (page: Page) =>
  page
    .locator("main [role=row]")
    .evaluateAll((items) =>
      items.map((li) => li.querySelector("[data-cell=title], .line-clamp-2")?.textContent ?? "")
    )
