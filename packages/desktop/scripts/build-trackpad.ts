import { execFileSync } from "node:child_process"
import { existsSync, mkdirSync } from "node:fs"
import { dirname, join } from "node:path"

export function buildTrackpad(directory: string) {
  if (process.platform !== "darwin") return
  const headers = join(dirname(process.execPath), "../include/node")
  if (!existsSync(join(headers, "node_api.h"))) {
    throw new Error(`Install Node.js with its Node-API headers at ${headers} to build PodList.`)
  }

  mkdirSync(directory, { recursive: true })
  const output = join(directory, "podlist-trackpad.node")
  execFileSync(
    "clang++",
    [
      "-std=c++17",
      "-O2",
      "-Wall",
      "-Wextra",
      "-bundle",
      "-fobjc-arc",
      "-undefined",
      "dynamic_lookup",
      "-arch",
      process.arch === "arm64" ? "arm64" : "x86_64",
      "-I",
      headers,
      "-framework",
      "AppKit",
      "-framework",
      "CoreGraphics",
      join(import.meta.dirname, "../native/trackpad.mm"),
      "-o",
      output
    ],
    { stdio: "inherit" }
  )
  return output
}

if (process.argv[1] === import.meta.filename) buildTrackpad(join(import.meta.dirname, "../build"))
