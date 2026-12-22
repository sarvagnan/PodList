// Stage a disposable Electron shell for the benchmark, bundled like
// packages/desktop/scripts/build-app.ts. Writes only under the output folder.
// Usage: node bench/electron-stage.mjs <new-output-dir>
import { createRequire } from "node:module"
import { pathToFileURL } from "node:url"
import { execFileSync } from "node:child_process"
import { cpSync, mkdirSync, symlinkSync, existsSync, writeFileSync } from "node:fs"
import { join, resolve, dirname } from "node:path"
import assert from "node:assert/strict"

const out = resolve(process.argv[2])
assert(!existsSync(out), out + " exists")
const repo = resolve(import.meta.dirname, "../../..")
const desktop = join(repo, "packages/desktop")
const { rolldown } = await import(
  pathToFileURL(createRequire(join(desktop, "package.json")).resolve("rolldown")).href
)
mkdirSync(join(out, "src"), { recursive: true })
for (const name of ["preload.cjs", "setup.html", "setup.js", "page.css"])
  cpSync(join(desktop, "src", name), join(out, "src", name))
// Native helpers resolve from ../build relative to the bundle.
symlinkSync(join(desktop, "build"), join(out, "build"))
const bundle = await rolldown({
  input: join(desktop, "src/main.ts"),
  platform: "node",
  external: ["electron"],
  cwd: desktop,
  // The shell imports web modules that reference Vite asset URLs. Resolve
  // them to file URLs; the main process uses their JavaScript fallbacks.
  plugins: [
    {
      name: "vite-asset-url",
      resolveId(id, importer) {
        if (id.includes("?url")) return "\0url:" + resolve(dirname(importer), id.split("?")[0])
      },
      load(id) {
        if (id.startsWith("\0url:"))
          return "export default " + JSON.stringify(pathToFileURL(id.slice(5)).href)
      }
    }
  ]
})
try {
  await bundle.write({ file: join(out, "src/main.js"), format: "esm", codeSplitting: false })
} finally {
  await bundle.close()
}
execFileSync(
  "pnpm",
  [
    "--filter",
    "@podlist/web",
    "exec",
    "vite",
    "build",
    "--mode",
    "desktop",
    "--outDir",
    join(out, "web")
  ],
  { cwd: repo, stdio: "inherit" }
)
const head = execFileSync("git", ["rev-parse", "HEAD"], { cwd: repo, encoding: "utf8" }).trim()
const dirty = execFileSync(
  "git",
  ["status", "--porcelain", "--", "packages/web", "packages/desktop", "packages/server"],
  { cwd: repo, encoding: "utf8" }
)
writeFileSync(
  join(out, "provenance.json"),
  JSON.stringify(
    { head, dirty: dirty.split("\n").filter(Boolean), created: new Date().toISOString() },
    null,
    1
  )
)
console.log(out)
