import { Toast } from "@base-ui/react/toast"
import { RegistryProvider } from "@effect/atom-react"
import { createRouter, RouterProvider } from "@tanstack/react-router"
import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { listScrollSelector } from "./lib/listScroll.ts"
import { preserveOverlayScroll } from "./lib/overlayScroll.ts"
import { lastScreen } from "./lib/remembered.ts"
import { initCoreWasm } from "./platform/CoreWasm.ts"
import { routeTree } from "./routeTree.gen.ts"
import { PwaUpgradeGate } from "./upgrade/PwaUpgradeGate.tsx"
import "./index.css"

// Warm the shared core while the app opens. Playback awaits it and can retry a failed load.
void initCoreWasm().catch(() => undefined)

// A new screen starts at the top; lists restore their own position (lib/scrollMemory.ts).
const router = createRouter({ routeTree, scrollToTopSelectors: [listScrollSelector] })
preserveOverlayScroll(router)
router.subscribe("onResolved", ({ toLocation }) =>
  lastScreen.set(toLocation.pathname + (toLocation.searchStr ?? ""))
)

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router
  }
}

const root = document.getElementById("root")
if (!root) throw new Error("Missing #root element")

createRoot(root).render(
  <StrictMode>
    <PwaUpgradeGate>
      <RegistryProvider>
        <Toast.Provider limit={1}>
          <RouterProvider router={router} />
        </Toast.Provider>
      </RegistryProvider>
    </PwaUpgradeGate>
  </StrictMode>
)
