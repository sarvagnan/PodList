import { Tooltip } from "@base-ui/react/tooltip"
import type * as React from "react"
import {
  cloneElement,
  type ReactElement,
  useEffect,
  useLayoutEffect,
  useRef,
  useState
} from "react"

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

const closeGraceMillis = 150

// Only one tooltip should be visible at a time (matching Tooltip.Provider):
// opening another Tip immediately dismisses any prior Tip still in its close grace period.
let activeTipDismiss: (() => void) | null = null

const claimActiveTip = (dismiss: () => void) => {
  if (activeTipDismiss !== null && activeTipDismiss !== dismiss) {
    activeTipDismiss()
  }
  activeTipDismiss = dismiss
}

const releaseActiveTip = (dismiss: (() => void) | null) => {
  if (dismiss !== null && activeTipDismiss === dismiss) {
    activeTipDismiss = null
  }
}

function TipPopup({
  anchor,
  label,
  onClose,
  onPopupPointerEnter,
  onPopupPointerLeave
}: {
  readonly anchor: HTMLElement
  readonly label: string
  readonly onClose: () => void
  readonly onPopupPointerEnter: () => void
  readonly onPopupPointerLeave: () => void
}) {
  const onCloseRef = useRef(onClose)
  useLayoutEffect(() => {
    onCloseRef.current = onClose
  })
  useLayoutEffect(() => {
    const close = () => onCloseRef.current()
    claimActiveTip(close)
    return () => releaseActiveTip(close)
  }, [])
  return (
    <Tooltip.Root open onOpenChange={(open) => !open && onClose()}>
      <Tooltip.Portal>
        <Tooltip.Positioner anchor={anchor} sideOffset={6} className="z-50">
          <Tooltip.Popup
            role="tooltip"
            onPointerEnter={onPopupPointerEnter}
            onPointerLeave={onPopupPointerLeave}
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
  const triggerHovered = useRef(false)
  const popupHovered = useRef(false)
  const focusVisible = useRef(false)
  const closeTimer = useRef<ReturnType<typeof setTimeout> | null>(null)

  const cancelClose = () => {
    if (closeTimer.current !== null) {
      clearTimeout(closeTimer.current)
      closeTimer.current = null
    }
  }
  const dismiss = () => {
    triggerHovered.current = false
    popupHovered.current = false
    focusVisible.current = false
    cancelClose()
    setAnchor(null)
  }
  const scheduleClose = () => {
    if (focusVisible.current || triggerHovered.current || popupHovered.current) return
    cancelClose()
    closeTimer.current = setTimeout(() => {
      closeTimer.current = null
      if (!focusVisible.current && !triggerHovered.current && !popupHovered.current) {
        setAnchor(null)
      }
    }, closeGraceMillis)
  }
  useEffect(
    () => () => {
      if (closeTimer.current !== null) {
        clearTimeout(closeTimer.current)
        closeTimer.current = null
      }
    },
    []
  )

  const props = children.props
  return (
    <>
      {cloneElement(children, {
        onPointerEnter: (event) => {
          props.onPointerEnter?.(event)
          if (event.pointerType !== "touch") {
            triggerHovered.current = true
            cancelClose()
            setAnchor(event.currentTarget)
          }
        },
        onPointerLeave: (event) => {
          props.onPointerLeave?.(event)
          triggerHovered.current = false
          scheduleClose()
        },
        onPointerDown: (event) => {
          props.onPointerDown?.(event)
          dismiss()
        },
        onFocus: (event) => {
          props.onFocus?.(event)
          if (isFocusVisible(event.currentTarget)) {
            focusVisible.current = true
            cancelClose()
            setAnchor(event.currentTarget)
          }
        },
        onBlur: (event) => {
          props.onBlur?.(event)
          focusVisible.current = false
          if (!triggerHovered.current && !popupHovered.current) {
            cancelClose()
            setAnchor(null)
          }
        },
        onKeyDown: (event) => {
          props.onKeyDown?.(event)
          if (event.key === "Escape") dismiss()
        }
      })}
      {anchor !== null && (
        <TipPopup
          anchor={anchor}
          label={label}
          onClose={dismiss}
          onPopupPointerEnter={() => {
            popupHovered.current = true
            cancelClose()
          }}
          onPopupPointerLeave={() => {
            popupHovered.current = false
            scheduleClose()
          }}
        />
      )}
    </>
  )
}
