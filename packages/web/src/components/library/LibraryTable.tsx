import { Link } from "@tanstack/react-router"
import { ArrowDown, ArrowUp, Settings } from "lucide-react"
import { useMemo } from "react"
import type { SubscriptionSummary } from "../../app/data.ts"
import { Tip } from "../feedback/Tip.tsx"
import { type RowCommand, RowMenu } from "../lists/RowMenu.tsx"
import { Artwork } from "../shell/Artwork.tsx"
import { RefreshPodcastButton } from "./RefreshPodcastButton.tsx"

// The Library on a wide screen (docs/design/ui-layout.md › Library, design C): a table.

export type SortKey = "title" | "unplayed"
export interface LibrarySort {
  readonly key: SortKey
  readonly ascending: boolean
}
/** The URL's form of a sort ("unplayed-desc"); A–Z by name is the default, left out. */
export const sortParam = {
  parse: (value: unknown): LibrarySort | undefined => {
    const [key, direction] = typeof value === "string" ? value.split("-") : []
    return (key === "title" || key === "unplayed") && (direction === "asc" || direction === "desc")
      ? { key, ascending: direction === "asc" }
      : undefined
  },
  format: (sort: LibrarySort) => `${sort.key}-${sort.ascending ? "asc" : "desc"}`
}
const nameCollator = new Intl.Collator(undefined, { sensitivity: "base" })
const byName = (a: SubscriptionSummary, b: SubscriptionSummary) =>
  nameCollator.compare(a.title, b.title)
export function LibraryTable({
  subscriptions,
  canEdit,
  wide,
  defaultSpeed,
  commandsFor,
  ticked,
  setTicked,
  sort,
  setSort,
  showExtras,
  complete = true
}: {
  readonly subscriptions: ReadonlyArray<SubscriptionSummary>
  readonly canEdit: boolean
  readonly wide: boolean
  readonly defaultSpeed: number
  readonly commandsFor: (subscription: SubscriptionSummary) => ReadonlyArray<RowCommand>
  readonly ticked: ReadonlySet<string>
  readonly setTicked: (ticked: ReadonlySet<string>) => void
  /** Kept in the URL, so a reload or Back keeps the order (DATA-06). */
  readonly sort: LibrarySort
  readonly setSort: (sort: LibrarySort) => void
  /** Speed, when there's room for it beside the podcast's name. */
  readonly showExtras: boolean
  /** Server continuation pages have a global order. Sort only once all rows are here. */
  readonly complete?: boolean
}) {
  // Sorted by a column's header, A–Z by name until one is chosen.
  const sorted = useMemo(
    () =>
      !complete
        ? subscriptions
        : [...subscriptions].sort((a, b) => {
            const order = sort.key === "unplayed" ? a.unplayed - b.unplayed : byName(a, b)
            // Equal by the chosen column: A–Z by name.
            return (sort.ascending ? order : -order) || byName(a, b)
          }),
    [complete, subscriptions, sort.key, sort.ascending]
  )
  const header = (key: SortKey, label: string, className: string, end = false) => {
    if (!complete)
      return (
        <th scope="col" className={className}>
          {label}
        </th>
      )
    const active = sort.key === key
    return (
      <th
        scope="col"
        aria-sort={active ? (sort.ascending ? "ascending" : "descending") : undefined}
        className={className}
      >
        <button
          type="button"
          onClick={() => setSort({ key, ascending: active ? !sort.ascending : key !== "unplayed" })}
          className={`-mx-1 inline-flex items-center gap-1 rounded px-1 uppercase hover:text-foreground ${end ? "flex-row-reverse" : ""} ${active ? "text-foreground" : ""}`}
        >
          {label}
          {active ? (
            sort.ascending ? (
              <ArrowUp aria-hidden="true" className="size-3.5" />
            ) : (
              <ArrowDown aria-hidden="true" className="size-3.5" />
            )
          ) : (
            <span aria-hidden="true" className="size-3.5" />
          )}
        </button>
      </th>
    )
  }
  const all = subscriptions.length > 0 && subscriptions.every((s) => ticked.has(s.id))
  const tick = (subscriptionId: string, on: boolean) => {
    const next = new Set(ticked)
    if (on) next.add(subscriptionId)
    else next.delete(subscriptionId)
    setTicked(next)
  }
  return (
    <div className="px-3 pb-8 md:px-6">
      {/* At very large text the table scrolls sideways in its own box, not the page. */}
      <div className="overflow-x-auto">
        <table className="w-full min-w-[40rem] table-fixed border-collapse text-row">
          <colgroup>
            {/* In rem, so the columns grow with the text (WTYPE-02). */}
            <col className="w-[3rem]" />
            <col />
            <col className="w-[7rem]" />
            {showExtras && <col className="w-[5rem]" />}
            <col className="w-[3.5rem]" />
            <col className="w-10" />
          </colgroup>
          <thead>
            <tr className="border-b text-left text-xs font-semibold tracking-[0.08em] text-muted-foreground uppercase">
              <th scope="col" className="py-2 pl-2">
                <input
                  type="checkbox"
                  aria-label={complete ? "Select every podcast" : "Select loaded podcasts"}
                  checked={all}
                  // Some, not all: the box says so (mixed), as the platform's do (CTRL-02).
                  ref={(box) => {
                    if (box) box.indeterminate = !all && subscriptions.some((s) => ticked.has(s.id))
                  }}
                  onChange={(event) =>
                    setTicked(new Set(event.target.checked ? subscriptions.map((s) => s.id) : []))
                  }
                  // Native inputs otherwise sit on the text baseline above the row centre (WTYPE-04).
                  className="size-4 align-middle accent-primary"
                />
              </th>
              {header("title", "Podcast", "py-2")}
              {header("unplayed", "Unplayed", "py-2 text-right", true)}
              {showExtras && (
                <th scope="col" className="py-2 text-right">
                  Speed
                </th>
              )}
              <th scope="col" className="py-2">
                <span className="sr-only">Settings</span>
              </th>
              <th scope="col" className="py-2">
                <span className="sr-only">Refresh</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {sorted.map((s) => {
              const on = ticked.has(s.id)
              return (
                <RowMenu
                  canEdit={canEdit}
                  wide={wide}
                  key={s.id}
                  commands={commandsFor(s)}
                  link={`/library/${s.id}`}
                  render={
                    <tr
                      className={`border-b data-[popup-open]:bg-secondary ${on ? "bg-accent/60" : "hover:bg-secondary/60"}`}
                    />
                  }
                >
                  <td className="py-2 pl-2">
                    <input
                      type="checkbox"
                      aria-label={`Select ${s.title}`}
                      checked={on}
                      onChange={(event) => tick(s.id, event.target.checked)}
                      // Native inputs otherwise sit on the text baseline above the row centre (WTYPE-04).
                      className="size-4 align-middle accent-primary"
                    />
                  </td>
                  <td className="py-2">
                    <span className="flex min-w-0 items-center gap-3">
                      <Artwork url={s.artworkUrl} name={s.title} size={40} />
                      <span className="min-w-0">
                        <Link
                          to="/library/$subscriptionId"
                          params={{ subscriptionId: s.id }}
                          className="block truncate font-medium hover:underline"
                        >
                          {s.title}
                        </Link>
                        <span className="block truncate text-small text-muted-foreground">
                          {s.customSettings === 0
                            ? "All defaults"
                            : `${s.customSettings} ${s.customSettings === 1 ? "custom setting" : "custom settings"}`}
                        </span>
                      </span>
                    </span>
                  </td>
                  <td className="py-2 text-right tabular-nums">{s.unplayed}</td>
                  {showExtras && (
                    <td
                      className={`py-2 text-right tabular-nums ${s.speed === null ? "text-muted-foreground" : ""}`}
                    >
                      {s.speed ?? defaultSpeed}×
                    </td>
                  )}
                  <td className="py-2 text-right">
                    <Tip label={`Settings for ${s.title}`}>
                      <Link
                        to="/library/$subscriptionId"
                        params={{ subscriptionId: s.id }}
                        aria-label={`Settings for ${s.title}`}
                        className="inline-grid size-10 place-items-center rounded-full text-muted-foreground hover:bg-secondary hover:text-foreground"
                      >
                        <Settings aria-hidden="true" className="size-[18px]" />
                      </Link>
                    </Tip>
                  </td>
                  <td className="py-2">
                    <RefreshPodcastButton id={s.id} title={s.title} compact />
                  </td>
                </RowMenu>
              )
            })}
          </tbody>
        </table>
      </div>
    </div>
  )
}
