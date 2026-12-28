import { readFileSync } from "node:fs"

export async function pair(file, port) {
  const { AccessStore } = await import("../../server/src/AccessStore.ts")
  const access = new AccessStore(file + ".access")
  try {
    return access.pair({
      name: "benchmark",
      code: readFileSync(access.setupPath, "utf8"),
      origin: "http://127.0.0.1:" + port,
      owner: false,
      recovery: false
    }).token
  } finally {
    access.close()
  }
}

export function median(values) {
  const sorted = [...values].sort((a, b) => a - b)
  return (sorted[Math.floor((sorted.length - 1) / 2)] + sorted[Math.floor(sorted.length / 2)]) / 2
}
