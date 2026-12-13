import { type ComponentProps, type RefObject, useEffect, useState } from "react"
import { createPortal } from "react-dom"
import { episodeSwipe } from "../../lib/remembered.ts"
import { hasTouchInput } from "../../lib/swipeActions.ts"
import { listenForEpisodeSwipes } from "./episodeSwipeGestures.ts"

type Hint = {
  readonly slot: HTMLDivElement
  readonly label: string
  readonly Icon: React.ComponentType<ComponentProps<"svg">>
}

/** The hint is mounted only for a gesture. The virtual list and its rows stay put. */
export function EpisodeSwipes({ root }: { readonly root: RefObject<HTMLElement | null> }) {
  const [hint, setHint] = useState<Hint | null>(null)
  useEffect(() => {
    const main = root.current
    const touch = hasTouchInput()
    const onTrackpadScroll = window.podlistApp?.onTrackpadScroll
    if (!main || (!touch && !onTrackpadScroll)) return
    const updateTouchChoices = () => {
      const choices = [episodeSwipe.get("left"), episodeSwipe.get("right")].filter(
        (choice) => choice !== "none"
      )
      if (choices.length === 0) main.removeAttribute("data-episode-swipe-choices")
      else main.dataset.episodeSwipeChoices = choices.join(" ")
    }
    const unsubscribe = touch ? episodeSwipe.onChange(updateTouchChoices) : undefined
    if (touch) updateTouchChoices()
    const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)")
    let clearHint: (() => void) | undefined
    const detach = listenForEpisodeSwipes(main, {
      ...(onTrackpadScroll ? { onTrackpadScroll } : {}),
      reveal(row, direction, { label, Icon }) {
        clearHint?.()
        const wrapper = row.parentElement!
        const slot = document.createElement("div")
        slot.dataset.episodeSwipeHint = direction
        slot.setAttribute("aria-hidden", "true")
        wrapper.append(slot)
        wrapper.setAttribute("data-episode-swipe-active", "")
        setHint({ slot, label, Icon })
        let distance = 0
        let timer: ReturnType<typeof setTimeout> | undefined
        const clear = () => {
          clearTimeout(timer)
          slot.remove()
          wrapper.removeAttribute("data-episode-swipe-active")
          wrapper.removeAttribute("data-episode-swipe-return")
          wrapper.style.removeProperty("--episode-swipe-offset")
          wrapper.style.removeProperty("--episode-swipe-distance")
          setHint((current) => (current?.slot === slot ? null : current))
          clearHint = undefined
        }
        clearHint = clear
        const offset = (value: number) => {
          distance = Math.abs(value)
          wrapper.style.setProperty("--episode-swipe-offset", `${value}px`)
          wrapper.style.setProperty("--episode-swipe-distance", `${distance}px`)
        }
        return {
          move(value, armed) {
            offset(value)
            slot.toggleAttribute("data-armed", armed)
          },
          close() {
            if (reducedMotion.matches || distance === 0) {
              clear()
              return
            }
            wrapper.setAttribute("data-episode-swipe-return", "")
            offset(0)
            timer = setTimeout(clear, 200)
          }
        }
      }
    })
    return () => {
      detach()
      unsubscribe?.()
      main.removeAttribute("data-episode-swipe-choices")
      clearHint?.()
    }
  }, [root])

  if (!hint) return null
  const { Icon, slot, label } = hint
  return createPortal(
    <span className="flex w-[84px] flex-col items-center gap-1 px-1 text-center text-xs leading-tight font-semibold">
      <Icon aria-hidden="true" className="size-5" />
      {label}
    </span>,
    slot
  )
}
