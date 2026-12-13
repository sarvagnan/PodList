import { useMinWidth } from "./useWide.ts"

export const listScrollSelector = "[data-list-scroll]"

/** The browser's list column takes over scrolling when the sidebar is visible. */
export function useListScroll() {
  const wide = useMinWidth("44rem")
  return import.meta.env.MODE !== "desktop" && wide
}
