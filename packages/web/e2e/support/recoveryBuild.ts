import { execFileSync } from "node:child_process"
import { join } from "node:path"

export default () => {
  if (process.env.PODLIST_RECOVERY_BUILD) return
  const web = join(import.meta.dirname, "../..")
  execFileSync(
    process.execPath,
    [
      "node_modules/vite/bin/vite.js",
      "build",
      "--logLevel=warn",
      "--emptyOutDir",
      `--outDir=${process.env.PODLIST_RECOVERY_OUTPUT}`
    ],
    { cwd: web, stdio: "inherit" }
  )
}
