import { Menu } from "@base-ui/react/menu"
import { Ellipsis } from "lucide-react"
import { useId, useRef, useState } from "react"
import { useMenuOpenTracker } from "../../lib/menuLayer.ts"
import { Tip } from "../feedback/Tip.tsx"
import { resolveRowCommands, type RowCommands, RowMenuItems } from "./RowMenu.tsx"

const focusMenuItem = (popupId: string, which: "first" | "last") => {
  const pick = () => {
    const popup = document.getElementById(popupId)
    if (!popup) return false
    const items = [
      ...popup.querySelectorAll<HTMLElement>(
        '[role="menuitem"]:not([aria-disabled="true"]), [role="menuitemcheckbox"]:not([aria-disabled="true"]), [role="menuitemradio"]:not([aria-disabled="true"])'
      )
    ]
    const target = which === "last" ? items.at(-1) : items[0]
    if (!target) return false
    target.focus()
    return true
  }
  requestAnimationFrame(() => {
    if (!pick()) requestAnimationFrame(() => void pick())
  })
}

/**
 * A row's commands behind a ⋯ button: where there is no right-click (a phone) and no room
 * for each command (AX-04). Moving an Entry, as well as dragging it, is one of them, so
 * reordering never needs a drag. Mounts Base UI's Menu lazily on open so virtual scrolling
 * never builds hidden popup subtrees per row.
 */
export function MoreMenu({
  commands,
  canEdit,
  label,
  link,
  sizeClass = "size-11",
  className = "text-muted-foreground hover:bg-secondary hover:text-foreground active:bg-input"
}: {
  readonly commands: RowCommands
  readonly canEdit: boolean
  /** Names the row it acts on: "More actions for <title>". */
  readonly label: string
  readonly link?: string
  readonly sizeClass?: string
  readonly className?: string
}) {
  const menuId = useId()
  const triggerRef = useRef<HTMLButtonElement>(null)
  const closingFromTrigger = useRef(false)
  const [mounted, setMounted] = useState(false)
  const [open, setOpen] = useState(false)
  const trackMenu = useMenuOpenTracker()
  const openMenu = (focus?: "first" | "last") => {
    setMounted(true)
    setOpen(true)
    trackMenu(true)
    if (focus !== undefined) focusMenuItem(menuId, focus)
  }
  return (
    <>
      <Tip label="More actions">
        <button
          ref={triggerRef}
          type="button"
          data-cell=""
          tabIndex={-1}
          aria-haspopup="menu"
          aria-expanded={open}
          aria-controls={open ? menuId : undefined}
          data-popup-open={open ? "" : undefined}
          aria-label={`More actions for ${label}`}
          onPointerDown={() => {
            if (open) closingFromTrigger.current = true
          }}
          onKeyDown={(event) => {
            if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return
            event.preventDefault()
            event.stopPropagation()
            openMenu(event.key === "ArrowUp" ? "last" : "first")
          }}
          onClick={() => {
            if (closingFromTrigger.current) {
              closingFromTrigger.current = false
              return
            }
            if (open) {
              setOpen(false)
              trackMenu(false)
              return
            }
            openMenu()
          }}
          className={`grid ${sizeClass} shrink-0 place-items-center rounded-full data-[popup-open]:bg-secondary ${className}`}
        >
          <Ellipsis aria-hidden="true" className="size-5" />
        </button>
      </Tip>
      {mounted && (
        <Menu.Root
          open={open}
          onOpenChange={(next) => {
            setOpen(next)
            trackMenu(next)
          }}
          onOpenChangeComplete={(stillOpen) => {
            if (!stillOpen) setMounted(false)
          }}
        >
          <Menu.Portal>
            <Menu.Positioner anchor={triggerRef} sideOffset={6} align="end" className="z-[60]">
              <Menu.Popup
                id={menuId}
                finalFocus={triggerRef}
                className="min-w-56 rounded-xl border bg-popover p-1 text-row text-popover-foreground shadow-lg"
              >
                <RowMenuItems
                  commands={resolveRowCommands(commands)}
                  canEdit={canEdit}
                  {...(link === undefined ? {} : { link })}
                />
              </Menu.Popup>
            </Menu.Positioner>
          </Menu.Portal>
        </Menu.Root>
      )}
    </>
  )
}
