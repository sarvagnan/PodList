import { useAtomValue } from "@effect/atom-react"
import { createFileRoute, Link } from "@tanstack/react-router"
import { AsyncResult } from "effect/reactivity"
import { ChevronRight, Plus, Settings } from "lucide-react"
import type * as React from "react"
import { useEffect, useRef, useState } from "react"
import { type SubscriptionSummary, subscriptionsAtom } from "../../app/data.ts"
import { useAppState, useCanEdit, useLibraryReady } from "../../app/hooks.ts"
import { useCopyText } from "../../components/feedback/useCopyLink.ts"
import { AddPodcastSheet } from "../../components/library/AddPodcastSheet.tsx"
import { LibraryTable, sortParam } from "../../components/library/LibraryTable.tsx"
import { OpmlStatus } from "../../components/library/OpmlFlow.tsx"
import { PullListContents } from "../../components/library/PullToRefresh.tsx"
import { RefreshPodcastButton } from "../../components/library/RefreshPodcastButton.tsx"
import { ListContinuation } from "../../components/lists/ListContinuation.tsx"
import { EmptyState, LoadingRows } from "../../components/lists/ListRow.tsx"
import { type RowCommand, RowMenu } from "../../components/lists/RowMenu.tsx"
import { Artwork } from "../../components/shell/Artwork.tsx"
import { PageHeader } from "../../components/shell/PageHeader.tsx"
import { useListScroll } from "../../lib/listScroll.ts"
import { librarySort } from "../../lib/remembered.ts"
import { useScrollMemory } from "../../lib/scrollMemory.ts"
import { usePagedItems } from "../../lib/usePagedItems.ts"
import { useMinWidth, useWidthInRem } from "../../lib/useWide.ts"

// The Library (docs/design/ui-layout.md › Library and Subscriptions): every Subscription,
// each opening its settings and Episodes. Add finds podcasts or takes a feed address;
// Settings imports OPML.

/** A plain left click; modified clicks keep their browser meaning. */
const plainClick = (event: React.MouseEvent) =>
  event.button === 0 && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey

export const Route = createFileRoute("/library/")({
  component: LibraryScreen,
  // ?add=true opens Add podcasts.
  validateSearch: (search: Record<string, unknown>): { add?: boolean; sort?: string } => {
    const sort = sortParam.parse(search.sort)
    return {
      ...(search.add === true || search.add === "true" ? { add: true } : {}),
      ...(sort ? { sort: sortParam.format(sort) } : {})
    }
  }
})

function LibraryScreen() {
  const result = useAtomValue(subscriptionsAtom)
  const paging = usePagedItems(AsyncResult.getOrElse(result, () => []))
  const subscriptions = paging.items
  const ready = useLibraryReady()
  const listScroll = useListScroll()
  const [scroller, setScroller] = useState<HTMLDivElement | null>(null)
  useScrollMemory(ready && !AsyncResult.isInitial(result), listScroll ? scroller : null)
  const [adding, setAdding] = useState(false)
  // ?add=true opens the sheet once, then leaves the URL so a reload doesn't open it again.
  const { add: addFromUrl, sort: sortFromUrl } = Route.useSearch()
  const sort = sortParam.parse(sortFromUrl) ?? { key: "title" as const, ascending: true }
  const navigate = Route.useNavigate()
  // The sort is remembered on this Device (DATA-06): coming back without one in the address
  // (the sidebar, a tab) puts the last one back, in the address too.
  useEffect(() => {
    if (sortFromUrl !== undefined) {
      librarySort.set(sortFromUrl)
      return
    }
    const last = sortParam.parse(librarySort.get() ?? undefined)
    if (last)
      void navigate({
        search: (rest) => ({ ...rest, sort: sortParam.format(last) }),
        replace: true
      })
  }, [sortFromUrl, navigate])
  useEffect(() => {
    if (!addFromUrl) return
    // Clean the URL first: the sheet's Back step must not lead back to ?add=true.
    void navigate({
      search: ({ add: _add, ...rest }) => rest,
      replace: true
    }).then(() => setAdding(true))
  }, [addFromUrl, navigate])
  const state = useAppState()
  const copy = useCopyText()
  // The table where its columns and a readable name fit at the text's size (in rem: the
  // fixed columns are 26.5rem, a name wants 14rem, the extras 13rem more); else the list.
  const contentRef = useRef<HTMLDivElement>(null)
  const contentRem = useWidthInRem(contentRef)
  const windowWide = useMinWidth("64rem")
  const canEdit = useCanEdit()
  const wide = windowWide && contentRem >= 44
  // Ticked rows of the desktop table; only podcasts still in the Library count.
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set())
  const chosen = wide ? subscriptions.filter((s) => ticked.has(s.id)).map((s) => s.id) : []
  // Esc clears the ticks, as in a View.
  const anyTicked = chosen.length > 0
  useEffect(() => {
    if (!anyTicked) return
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return
      if (document.querySelector('[data-sheet], [role="alertdialog"], [role="menu"]')) return
      setTicked(new Set())
    }
    document.addEventListener("keydown", onKey)
    return () => document.removeEventListener("keydown", onKey)
  }, [anyTicked])
  const commandsFor = (s: SubscriptionSummary): ReadonlyArray<RowCommand> => [
    {
      label: "Open",
      run: () => void navigate({ to: "/library/$subscriptionId", params: { subscriptionId: s.id } })
    },
    { separator: true },
    { separator: true },
    { label: "Copy feed address", run: () => void copy(() => s.feedUrl, "Feed address") }
  ]
  const add = (
    <button
      type="button"
      onClick={() => setAdding(true)}
      className="inline-flex h-10 shrink-0 items-center gap-1.5 rounded-full bg-primary px-4 text-row font-semibold text-primary-foreground hover:bg-primary/90 active:bg-primary/80"
    >
      <Plus aria-hidden="true" className="size-4" />
      Add podcasts
    </button>
  )
  const screen = (
    // Measured for the table-or-list choice (and the table's extra columns).
    <div
      ref={contentRef}
      data-pull-to-refresh={chosen.length > 0 ? "blocked" : ""}
      className="max-w-[960px]"
    >
      <PageHeader
        narrow
        title="Library"
        {...(subscriptions.length > 0
          ? {
              subtitle: `${paging.total} ${paging.total === 1 ? "Subscription" : "Subscriptions"}`
            }
          : {})}
        actions={
          chosen.length > 0 ? null : (
            <div className="flex items-center gap-2">
              {/* The phone has no sidebar: Settings lives here. */}
              <Link
                to="/settings"
                aria-label="Settings"
                className="grid size-11 place-items-center rounded-full bg-secondary hover:bg-input active:bg-input/70 md:hidden"
              >
                <Settings aria-hidden="true" className="size-5" />
              </Link>
              {add}
            </div>
          )
        }
      />
      <OpmlStatus />
      <PullListContents>
        {AsyncResult.isInitial(result) || (subscriptions.length === 0 && !ready) ? (
          <LoadingRows label="Loading your Library" />
        ) : subscriptions.length === 0 ? (
          <EmptyState title="No Subscriptions yet">
            Add podcasts by name or by feed address. Import another app’s OPML file in{" "}
            <Link
              to="/settings"
              search={{ group: "playlists" }}
              className="font-medium text-primary underline underline-offset-2"
            >
              Settings
            </Link>
            . Their Episodes then appear in your Views.
          </EmptyState>
        ) : wide && state !== null ? (
          <LibraryTable
            subscriptions={subscriptions}
            canEdit={canEdit}
            wide={windowWide}
            complete={!paging.more}
            defaultSpeed={state.playbackSettings.speed}
            commandsFor={commandsFor}
            ticked={ticked}
            setTicked={setTicked}
            showExtras={contentRem >= 57}
            sort={sort}
            setSort={(next) =>
              void navigate({
                search: ({ sort: _, ...rest }) => {
                  const plain = next.key === "title" && next.ascending
                  // A–Z is the default: forgotten, so it stays the default next time.
                  if (plain) librarySort.set(null)
                  return plain ? rest : { ...rest, sort: sortParam.format(next) }
                },
                replace: true
              })
            }
          />
        ) : (
          <section aria-labelledby="podcasts" className="px-3 md:px-6">
            <h2
              id="podcasts"
              className="px-2 pb-1 text-xs font-semibold tracking-[0.08em] text-muted-foreground uppercase"
            >
              Podcasts · {subscriptions.length}
            </h2>
            <ul>
              {subscriptions.map((s) => (
                <RowMenu
                  key={s.id}
                  commands={commandsFor(s)}
                  canEdit={canEdit}
                  wide={windowWide}
                  link={`/library/${s.id}`}
                  render={
                    // oxlint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-noninteractive-element-interactions -- The title link is the keyboard way in; this only widens the mouse target.
                    <li
                      onClick={(event: React.MouseEvent) => {
                        if (!plainClick(event) || !windowWide) return
                        if ((event.target as Element).closest("a, button")) return
                        if (window.getSelection()?.isCollapsed === false) return
                        void navigate({
                          to: "/library/$subscriptionId",
                          params: { subscriptionId: s.id }
                        })
                      }}
                      className="relative flex min-h-16 items-center gap-3 border-b px-2 py-2.5 last:border-b-0 hover:bg-secondary/60 data-[popup-open]:bg-secondary lg:cursor-pointer"
                    />
                  }
                >
                  <Artwork url={s.artworkUrl} name={s.title} size={48} />
                  <span className="min-w-0 flex-1">
                    {/* The whole row on the phone; on desktop only the title is the link,
                      so the rest keeps the row's own menu (BROWSER-06). */}
                    <Link
                      to="/library/$subscriptionId"
                      params={{ subscriptionId: s.id }}
                      className="block truncate text-row font-medium hover:underline max-lg:after:absolute max-lg:after:inset-0 max-lg:after:rounded-lg max-lg:after:content-['']"
                    >
                      {s.title}
                    </Link>
                    {/* The count shares the second line, so a long name keeps the row's
                      width at large text sizes. */}
                    <span className="mt-0.5 block truncate text-small text-muted-foreground">
                      {[s.author, `${s.unplayed} unplayed`].filter(Boolean).join(" · ")}
                    </span>
                  </span>
                  <RefreshPodcastButton id={s.id} title={s.title} compact />
                  <ChevronRight aria-hidden="true" className="size-4 text-muted-foreground" />
                </RowMenu>
              ))}
            </ul>
          </section>
        )}
        {paging.more && (
          <p className="px-6 text-small text-muted-foreground">
            Load the remaining podcasts to sort the whole Library.
          </p>
        )}
        <ListContinuation {...paging} root={listScroll ? scroller : null} />
      </PullListContents>
      {adding && <AddPodcastSheet open={adding} onOpenChange={setAdding} />}
    </div>
  )
  return (
    <div ref={setScroller} data-list-scroll={listScroll ? "" : undefined}>
      {screen}
    </div>
  )
}
