import { describe, expect, it } from "vitest"
import { publishedChoice, withPublished } from "./viewEdit.ts"

describe("editing a View", () => {
  it("reads and writes the Published choice", () => {
    expect(publishedChoice({})).toBe("any")
    const week = withPublished({}, "7")
    expect(week.published).toEqual({ _tag: "LastDays", days: 7 })
    expect(publishedChoice(week)).toBe("7")
    expect(publishedChoice(withPublished({}, "between"))).toBe("between")
    expect(withPublished(week, "any")).toEqual({})
  })
})
