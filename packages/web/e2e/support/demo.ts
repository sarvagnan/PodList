import { test } from "@playwright/test"
import { type Demo, startDemo } from "../../ui-flows/demo.mjs"

/** Register a fresh demo per test in the calling suite. */
export const demoPerTest = (options?: Parameters<typeof startDemo>[0]) => {
  let demo: Demo
  test.beforeEach(async () => {
    demo = await startDemo(options)
  })
  test.afterEach(() => demo?.stop())
  return {
    get base() {
      return demo.base
    },
    get fixtures() {
      return demo.fixtures
    }
  }
}
