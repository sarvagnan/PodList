import { Tooltip } from "@base-ui/react/tooltip"
import type * as React from "react"
import { cloneElement, type ReactElement, useState } from "react"

type TriggerProps = {
  readonly onPointerEnter?: React.PointerEventHandler<HTMLElement>
  readonly onPointerLeave?: React.PointerEventHandler<HTMLElement>
  readonly onPointerDown?: React.PointerEventHandler<HTMLElement>
  readonly onFocus?: React.FocusEventHandler<HTMLElement>
  readonly onBlur?: React.FocusEventHandler<HTMLElement>
  readonly onKeyDown?: React.KeyboardEventHandler<HTMLElement>
}

const isFocusVisible = (element: HTMLElement) => {
  try {
    return element.matches(":focus-visible")
  } catch {
    return false
  }
}

function TipPopup({
  anchor,
  label,
  onClose
}: {
  readonly anchor: HTMLElement
  readonly label: string
  readonly onClose: () => void
}) {
  return (
    <Tooltip.Root open onOpenChange={(open) => !open && onClose()}>
      <Tooltip.Portal>
        <Tooltip.Positioner anchor={anchor} sideOffset={6} className="z-50">
          <Tooltip.Popup
            role="tooltip"
            className="max-w-64 rounded-md bg-foreground px-2 py-1 text-xs font-medium text-background shadow-md"
          >
            {label}
          </Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  )
}

/**
 * A short label for an icon-only control, shown on hover and on keyboard focus (PTR-04).
 * The control keeps its own accessible name; Base UI's Tooltip mounts only while shown,
 * avoiding per-row Floating UI overhead during virtual scrolling without remounting the trigger.
 */
export function Tip({
  label,
  children
}: {
  readonly label: string
  /** The control: a button element, whose props and ref the tooltip merges with its own. */
  readonly children: ReactElement<TriggerProps>
}) {
  const [anchor, setAnchor] = useState<HTMLElement | null>(null)
  const props = children.props
  return (
    <>
      {cloneElement(children, {
        onPointerEnter: (event) => {
          props.onPointerEnter?.(event)
          if (event.pointerType !== "touch") setAnchor(event.currentTarget)
        },
        onPointerLeave: (event) => {
          props.onPointerLeave?.(event)
          setAnchor(null)
        },
        onPointerDown: (event) => {
          props.onPointerDown?.(event)
          setAnchor(null)
        },
        onFocus: (event) => {
          props.onFocus?.(event)
          if (isFocusVisible(event.currentTarget)) setAnchor(event.currentTarget)
        },
        onBlur: (event) => {
          props.onBlur?.(event)
          setAnchor(null)
        },
        onKeyDown: (event) => {
          props.onKeyDown?.(event)
          if (event.key === "Escape") setAnchor(null)
        }
      })}
      {anchor !== null && (
        <TipPopup anchor={anchor} label={label} onClose={() => setAnchor(null)} />
      )}
    </>
  )
}
