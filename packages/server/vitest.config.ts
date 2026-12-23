import { defineProject } from "vitest/config"

export default defineProject({
  test: {
    name: "server",
    include: ["test/**/*.test.ts"],
    environment: "node",
    // For a failure only. A CI disk can stall a small SQLite commit for many seconds.
    testTimeout: 30_000
  }
})
