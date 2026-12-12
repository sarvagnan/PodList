import { Menu } from "@base-ui/react/menu"
import { Check } from "lucide-react"
import type * as React from "react"
import {
  cloneElement,
  type ReactElement,
  type ReactNode,
  useEffect,
  useId,
  useRef,
  useState
} from "react"
import { useMenuOpenTracker } from "../../lib/menuLayer.ts"
import { inMacApp } from "../../lib/share.ts"
import { useCopyLink } from "../feedback/useCopyLink.ts"
import { episodeSwipeRef, type SwipeEffect } from "../episodes/episodeSwipeCommands.ts"

// A row's right-click menu, described once: a Base UI menu in a desktop browser (mounted
// lazily on contextmenu so scrolling rows carry zero Floating UI overhead), a native menu
// in the Mac app (packages/desktop/src/main.ts reads data-row-menu and sends the chosen
// label back as "podlist:row-menu"), and on the phone the browser's own long-press menu,
// which keeps links working.

export type RowCommand =
  | {
      readonly label: string
      readonly run: () => void
      /** The effect this command has when chosen by an Episode swipe. */
      readonly swipe?: SwipeEffect
      /** A choice that is on or off (shown with a tick). */
      readonly checked?: boolean
    }
  | { readonly separator: true }

export type RowCommands = ReadonlyArray<RowCommand> | (() => ReadonlyArray<RowCommand>)

export const resolveRowCommands = (commands: RowCommands): ReadonlyArray<RowCommand> =>
  typeof commands === "function" ? commands() : commands

export interface RowMenuProps {
  readonly commands: RowCommands
  readonly canEdit: boolean
  readonly wide: boolean
  /** Space-separated swipe choices supported on this row, used by touch-action CSS. */
  readonly swipe?: string | undefined
  /** The row's page in the app: adds Copy Link, a link to the PodList server (and in the
   * Mac app, Open in Browser). No "Open in New Tab": PodList runs in one tab at a time, so
   * a second would only offer to take over. The browser's own menu on a title link still
   * has it. */
  readonly link?: string
  /** The row element; the menu opens from anywhere in it. */
  readonly render: ReactElement<Record<string, unknown>>
  readonly children: ReactNode
}

/** What the Mac app reads for its native menu (data-row-menu). */
export interface NativeRowMenu {
  readonly id: string
  /** The commands, with null for a separator. */
  readonly items: ReadonlyArray<{
    readonly label: string
    readonly checked?: boolean
    readonly enabled?: boolean
  } | null>
  readonly link?: string
}

const allowed = (canEdit: boolean, command: string) => canEdit || /^(Open|Copy)/.test(command)

const itemClass =
  "flex min-h-10 cursor-default items-center rounded-lg px-3 outline-none data-[highlighted]:bg-secondary"

/** The commands as menu items, for a row's right-click menu or its More menu. */
export function RowMenuItems({
  commands,
  canEdit,
  link
}: {
  readonly commands: ReadonlyArray<RowCommand>
  readonly canEdit: boolean
  readonly link?: string
}) {
  const copy = useCopyLink()
  const all: ReadonlyArray<RowCommand> =
    link === undefined
      ? commands
      : [...commands, { separator: true }, { label: "Copy link", run: () => void copy(link) }]
  return all.map((command, index) =>
    "separator" in command ? (
      // oxlint-disable-next-line react/no-array-index-key -- Separators have no identity of their own.
      <Menu.Separator key={`separator-${index}`} className="my-1 h-px bg-border" />
    ) : command.checked === undefined ? (
      <Menu.Item
        key={command.label}
        disabled={!allowed(canEdit, command.label)}
        onClick={command.run}
        className={itemClass}
      >
        {command.label}
      </Menu.Item>
    ) : (
      <Menu.CheckboxItem
        key={command.label}
        checked={command.checked}
        disabled={!canEdit}
        onCheckedChange={command.run}
        // A choice made from a right-click menu is the whole errand: the menu goes.
        closeOnClick
        className={`${itemClass} gap-2 pl-2`}
      >
        <span className="grid w-4 place-items-center">
          <Menu.CheckboxItemIndicator>
            <Check aria-hidden="true" className="size-4" />
          </Menu.CheckboxItemIndicator>
        </span>
        {command.label}
      </Menu.CheckboxItem>
    )
  )
}

/** Where focus was when each row's menu was opened, to return it there on close. */
const openedFrom = new WeakMap<HTMLElement, Element | null>()

/** Desktop right-click menu branch: scoped so narrowing past 64rem unmounts it and releases menuLayer. */
function WideRowMenu({ commands, canEdit, link, render, children }: Omit<RowMenuProps, "wide">) {
  // Closing the menu returns focus to the row (WKEY-03): to what had focus in it, or its
  // title. A row that has gone (Mark Played in an Unplayed View) leaves focus to the list.
  const row = useRef<HTMLElement | null>(null)
  const [popup, setPopup] = useState<{
    readonly open: boolean
    readonly x: number
    readonly y: number
  } | null>(null)
  const trackMenu = useMenuOpenTracker()
  const backToRow = () => {
    const element = row.current
    if (element === null || !element.isConnected) return false
    const before = openedFrom.get(element)
    if (before instanceof HTMLElement && before.isConnected && element.contains(before))
      return before
    return (
      element.querySelector<HTMLElement>("[data-cell=title], a[href]") ??
      element.querySelector<HTMLElement>("button, [tabindex]") ??
      false
    )
  }
  const existingOnContextMenu = render.props.onContextMenu as
    | React.MouseEventHandler<HTMLElement>
    | undefined
  return (
    <>
      {cloneElement(
        render,
        {
          "data-popup-open": popup?.open ? "" : undefined,
          onContextMenu: (event: React.MouseEvent<HTMLElement>) => {
            existingOnContextMenu?.(event)
            const element = event.currentTarget
            row.current = element
            openedFrom.set(element, document.activeElement)
            const target = event.target as Element
            const selected = window.getSelection()
            // Links, fields and selected text keep the browser's own menu (BROWSER-06).
            if (
              target.closest('a[href], textarea, input:not([type="checkbox"], [type="radio"])') ||
              (selected !== null && !selected.isCollapsed && element.contains(selected.anchorNode))
            ) {
              return
            }
            event.preventDefault()
            setPopup({ open: true, x: event.clientX, y: event.clientY })
            trackMenu(true)
          }
        },
        children
      )}
      {popup !== null && (
        <Menu.Root
          open={popup.open}
          onOpenChange={(next) => {
            setPopup((prev) => (prev ? { ...prev, open: next } : null))
            trackMenu(next)
          }}
          onOpenChangeComplete={(stillOpen) => {
            if (!stillOpen) setPopup(null)
          }}
        >
          <Menu.Portal>
            <Menu.Positioner
              anchor={{
                getBoundingClientRect: () =>
                  DOMRect.fromRect({ x: popup.x, y: popup.y, width: 0, height: 0 })
              }}
              side="bottom"
              align="start"
              className="z-50"
            >
              <Menu.Popup
                finalFocus={backToRow}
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

export function RowMenu({ commands, canEdit, wide, swipe, link, render, children }: RowMenuProps) {
  const id = useId()
  // The Mac app's menu answers with a label; run that command as it is now.
  const current = useRef(commands)
  current.current = commands
  useEffect(() => {
    if (!inMacApp) return
    const onChoose = (event: Event) => {
      const chosen = (event as CustomEvent<{ id: string; label: string }>).detail
      if (chosen.id !== id) return
      for (const command of resolveRowCommands(current.current)) {
        if (
          "label" in command &&
          command.label === chosen.label &&
          (command.checked === undefined ? allowed(canEdit, command.label) : canEdit)
        )
          command.run()
      }
    }
    document.addEventListener("podlist:row-menu", onChoose)
    return () => document.removeEventListener("podlist:row-menu", onChoose)
  }, [id, canEdit])

  const surface =
    swipe && canEdit
      ? cloneElement(render, {
          ...episodeSwipeRef(
            () => resolveRowCommands(current.current),
            render.props.ref as React.Ref<HTMLElement> | undefined
          ),
          "data-episode-swipe-actions": swipe
        })
      : render

  if (inMacApp) {
    const resolved = resolveRowCommands(commands)
    const native: NativeRowMenu = {
      id,
      items: resolved.map((c) =>
        "separator" in c
          ? null
          : {
              label: c.label,
              enabled: c.checked === undefined ? allowed(canEdit, c.label) : canEdit,
              ...(c.checked === undefined ? {} : { checked: c.checked })
            }
      ),
      ...(link === undefined ? {} : { link })
    }
    return cloneElement(surface, { "data-row-menu": JSON.stringify(native) }, children)
  }
  if (!wide) return cloneElement(surface, {}, children)
  return (
    <WideRowMenu
      commands={commands}
      canEdit={canEdit}
      render={surface}
      {...(link === undefined ? {} : { link })}
    >
      {children}
    </WideRowMenu>
  )
}
