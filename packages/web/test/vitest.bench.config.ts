import { playwright } from "@vitest/browser-playwright"
import { defineConfig } from "vitest/config"

export default defineConfig({
  test: {
    include: ["test/**/*.bench.test.ts"],
    fileParallelism: false,
    testTimeout: 120_000,
    browser: {
      enabled: true,
      headless: true,
      provider: playwright({
        launchOptions: { args: ["--autoplay-policy=no-user-gesture-required"] }
      }),
      instances: [{ browser: "chromium" }]
    }
  },
  resolve: {
    alias: { "#client": new URL("../src/data/DesktopClient.tsx", import.meta.url).pathname }
  },
  worker: { format: "es" },
  optimizeDeps: {
    include: ["react/jsx-dev-runtime", "@podlist/domain > saxes"],
    exclude: ["@effect/wa-sqlite", "@effect/sql-sqlite-wasm"]
  }
})
