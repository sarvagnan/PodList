import { beforeAll } from "vitest"
import { initCoreWasm } from "./platform/CoreWasm.ts"

// React 19 checks this flag before allowing act(...) in non-Jest test runners.
;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

beforeAll(async () => {
  await initCoreWasm()
})
