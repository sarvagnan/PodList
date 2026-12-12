import { BringOverPrompt } from "../library/DesktopBringOver.tsx"
import { DesktopCreatedView } from "../views/DesktopCreatedView.tsx"
import { DesktopLibraryDrop } from "./DesktopLibraryDrop.tsx"
import { DesktopOpenLinks } from "./DesktopOpenLinks.tsx"
import { DesktopOpenOpml } from "./DesktopOpenOpml.tsx"
import { DesktopRestoredEntries } from "./DesktopRestoredEntries.tsx"

export function DesktopMainNotices() {
  return (
    <>
      <DesktopRestoredEntries />
      <DesktopCreatedView />
    </>
  )
}

export function DesktopShellOverlays() {
  return (
    <>
      <BringOverPrompt />
      <DesktopLibraryDrop />
      <DesktopOpenLinks />
      <DesktopOpenOpml />
    </>
  )
}
