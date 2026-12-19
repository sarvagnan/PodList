// Warm the shared Node bytecode cache before workers start their isolated servers.
// This keeps repeated framework compilation out of browser concurrency/load tests.
import { flushCompileCache } from "node:module"
import { tmpdir } from "node:os"
import { basename, dirname, resolve } from "node:path"
import { realpathSync } from "node:fs"

// This entry point may only serve a harness-created throwaway database.
const dir = realpathSync(dirname(resolve(process.env.DATABASE_PATH ?? "")))
if (dirname(dir) !== realpathSync(tmpdir()) || !/^podlist-(demo|wire-bench)-/.test(basename(dir)))
  throw new Error("Demo server requires an isolated fixture directory")

const { startServer } = await import("../../server/src/start.ts")
startServer(true)
flushCompileCache()
// Module compilation is fixture setup, before API readiness is meaningful.
if (process.send) process.send({ type: "podlist-demo-loaded" }, () => process.disconnect())
