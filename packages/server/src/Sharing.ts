import { execFile } from "node:child_process"
import { promisify } from "node:util"
import { AccessError } from "./AccessStore.ts"

const command = promisify(execFile)
async function tailscale(...args: string[]) {
  return (await command("tailscale", args, { timeout: 5000, maxBuffer: 1024 * 1024 })).stdout
}
type Serve = {
  TCP?: Record<string, unknown>
  Web?: Record<string, { Handlers?: Record<string, { Proxy?: string }> }>
  AllowFunnel?: Record<string, boolean>
}
export class Sharing {
  private readonly origin: string | undefined
  private readonly target: string
  private readonly manage: boolean
  constructor(options: {
    host: string
    port: number
    publicOrigin?: string | undefined
    manage?: boolean | undefined
  }) {
    this.origin = options.publicOrigin
    this.target = "http://127.0.0.1:" + options.port
    this.manage = options.manage === true && options.host === "127.0.0.1"
  }
  async status() {
    const unknown = { state: "Unavailable", canChange: false }
    if (!this.origin?.endsWith(".ts.net")) return unknown
    try {
      const config = JSON.parse(await tailscale("serve", "status", "--json")) as Serve
      const key = new URL(this.origin).hostname + ":443"
      const mapping = config.Web?.[key]?.Handlers?.["/"]
      if (config.AllowFunnel?.[key])
        return { state: "Public Funnel enabled. Check Tailscale.", canChange: false }
      if (mapping?.Proxy === this.target) return { state: "Tailnet only", canChange: this.manage }
      if (mapping || config.TCP?.["443"])
        return { state: "HTTPS port already in use", canChange: false }
      const self = JSON.parse(await tailscale("status", "--json")) as {
        Self?: { DNSName?: string }
      }
      return {
        state: "Off",
        canChange:
          this.manage && self.Self?.DNSName?.replace(/\.$/, "") === new URL(this.origin).hostname
      }
    } catch {
      return unknown
    }
  }
  async set(enable: boolean) {
    const current = await this.status()
    if (!current.canChange || current.state !== (enable ? "Off" : "Tailnet only"))
      throw new AccessError(409, "Check the server's Tailscale configuration.")
    try {
      if (enable) await tailscale("serve", "--bg", "--https=443", this.target)
      else await tailscale("serve", "--https=443", "--set-path=/", "off")
    } catch {
      throw new AccessError(503, "Tailscale did not accept this change. Check operator access.")
    }
  }
}
