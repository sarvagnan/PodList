/// <reference lib="webworker" />
import { initCoreWasm } from "./CoreWasm.ts"
import { execute, type Request, type WorkReply } from "./localWorkTasks.ts"

declare const self: DedicatedWorkerGlobalScope

const wasmReady = initCoreWasm().catch(() => undefined)
let chain: Promise<void> = wasmReady.then(() => undefined)

self.addEventListener("message", ({ data }: MessageEvent<{ id: number; request: Request }>) => {
  const { id, request } = data
  chain = chain.then(() => {
    let reply: WorkReply
    try {
      reply = { id, result: execute(request) }
    } catch (error) {
      reply = { id, error: error instanceof Error ? error.message : String(error) }
    }
    // oxlint-disable-next-line unicorn/require-post-message-target-origin -- DedicatedWorkerGlobalScope.postMessage has no target origin.
    self.postMessage(reply)
  })
})
