import { useRouter } from "@tanstack/react-router"
import { useEffect, useRef } from "react"
import { scrollEntry } from "./overlayScroll.ts"

const indexKey = "__TSR_index"

/**
 * Back closes one overlay layer at a time (BROWSER-01): each open layer (a sheet, the
 * Now Playing drawer, each page stacked in it) adds a history entry at the same address,
 * so Back pops the top layer instead of leaving the screen beneath. Closing a layer some
 * other way takes its entry back off.
 *
 * `depth` is how many layers are open; `popOne` closes the top one.
 */
export function useBackLayers(depth: number, popOne: () => void) {
  const { history } = useRouter()
  // The history index of each entry this overlay added, bottom first.
  const pushed = useRef<Array<number>>([])
  const afterClose = useRef<(() => void) | undefined>(undefined)
  const pop = useRef(popOne)
  pop.current = popOne

  useEffect(
    () =>
      history.subscribe(({ location }) => {
        const index = location.state[indexKey] ?? 0
        const popped = pushed.current.filter((i) => i > index).length
        if (popped === 0) return
        pushed.current = pushed.current.filter((i) => i <= index)
        for (let i = 0; i < popped; i++) pop.current()
      }),
    [history]
  )

  useEffect(() => {
    while (pushed.current.length < depth) {
      history.push(history.location.href, {
        podlistLayer: true,
        podlistScrollEntry: scrollEntry(history.location.state)
      })
      // The router batches pushes made in one tick into a single browser entry; each layer
      // needs its own (opening the drawer straight on Up next adds two at once), or
      // closing goes Back one entry too far.
      history.flush()
      pushed.current.push(history.location.state[indexKey] ?? 0)
    }
    const extra = pushed.current.length - depth
    const next = depth === 0 ? afterClose.current : undefined
    if (depth === 0) afterClose.current = undefined
    if (extra > 0) {
      const top = pushed.current.at(-1)
      pushed.current = pushed.current.slice(0, depth)
      // Only when this overlay's entries are still on top: never undo a navigation.
      if (top !== undefined && top === history.location.state[indexKey]) {
        if (next === undefined) {
          history.go(-extra)
          return
        }
        // Wait for the underlying history entry before following a link from the overlay.
        const stop = history.subscribe(({ location }) => {
          if (location.state[indexKey] !== top - extra) return
          stop()
          queueMicrotask(next)
        })
        history.go(-extra)
        return stop
      }
    }
    next?.()
  }, [depth, history])

  useEffect(
    () => () => {
      const top = pushed.current.at(-1)
      const count = pushed.current.length
      pushed.current = []
      if (count > 0 && top === history.location.state[indexKey]) history.go(-count)
    },
    [history]
  )

  return (action: () => void) => {
    afterClose.current = action
  }
}
