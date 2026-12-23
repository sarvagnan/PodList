import type { CoreWasmClient } from "./CoreWasm.ts"

// Apart from `CoreWasm.ts`, whose import of the WASM file only Vite understands: Electron's
// main process shares code that uses the core where there is one, and never loads it.

let ready: CoreWasmClient | undefined

/** Returns the initialized Rust WASM core synchronously once loaded. */
export function getCoreWasm(): CoreWasmClient | undefined {
  return ready
}

export function setCoreWasm(client: CoreWasmClient) {
  ready = client
}
