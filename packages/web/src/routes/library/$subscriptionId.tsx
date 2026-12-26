import { Popover } from "@base-ui/react/popover"
import { Toast } from "@base-ui/react/toast"
import { useAtomSet, useAtomValue } from "@effect/atom-react"
import { Operation, type PlaybackSettings } from "@podlist/domain"
import { createFileRoute, Link } from "@tanstack/react-router"
import { Schema } from "effect"
import { AsyncResult } from "effect/reactivity"
import { ChevronRight, X } from "lucide-react"
import { useCallback, useEffect, useId, useMemo, useState } from "react"
import { filterEpisodesAtom, subscriptionAtom } from "../../app/data.ts"
import { bulkActionAtom } from "../../app/episodeActions.ts"
import { useAppState, useCanEdit } from "../../app/hooks.ts"
import { subscribeAtom, unsubscribeAtom } from "../../app/library.ts"
import { recordAtom } from "../../app/runtime.ts"
import { BulkBar } from "../../components/episodes/BulkBar.tsx"
import { DetailColumn } from "../../components/episodes/DetailColumn.tsx"
import { EpisodeList } from "../../components/episodes/EpisodeList.tsx"
import {
  EpisodePanelContent,
  focusEpisodeRow
} from "../../components/episodes/EpisodePanelContent.tsx"
import { useConfirm } from "../../components/feedback/useConfirm.ts"
import { PullListContents } from "../../components/library/PullToRefresh.tsx"
import { RefreshPodcastButton } from "../../components/library/RefreshPodcastButton.tsx"
import { SubscriptionButton } from "../../components/library/SubscriptionButton.tsx"
import { EmptyState, LoadingRows } from "../../components/lists/ListRow.tsx"
import { AudioFields } from "../../components/library/AudioFields.tsx"
import { fieldControl, SettingsRow } from "../../components/lists/SettingsRow.tsx"
import { Artwork } from "../../components/shell/Artwork.tsx"
import { PageHeader } from "../../components/shell/PageHeader.tsx"
import { serverUnavailable } from "../../lib/connectionMessage.ts"
import { useListScroll } from "../../lib/listScroll.ts"
import { feedAddress } from "../../lib/feedAddress.ts"
import { subscriptionSettingsOpen } from "../../lib/remembered.ts"
import { usePagedItems } from "../../lib/usePagedItems.ts"
import { useMinWidth } from "../../lib/useWide.ts"

// One Subscription (docs/design/ui-layout.md › Library and Subscriptions): its settings —
// the Played threshold in seconds and Playback Settings overrides, each "Default" until
// changed — Mark all Played, Unsubscribe, and its Episodes.

export const Route = createFileRoute("/library/$subscriptionId")({
  component: SubscriptionScreen,
  remountDeps: ({ params }) => params.subscriptionId,
  validateSearch: (search: Record<string, unknown>): { episode?: string } =>
    typeof search.episode === "string" ? { episode: search.episode } : {}
})

// The popover is portalled outside the main edit fieldset. Keep its controls
// subject to the same readiness and sync restrictions.
function PodcastSettings({
  title,
  children
}: {
  readonly title: string
  readonly children: React.ReactNode
}) {
  const canEdit = useCanEdit()
  return (
    <Popover.Root>
      <Popover.Trigger
        data-podcast-settings=""
        className="min-h-10 rounded-full bg-secondary px-4 text-row font-medium hover:bg-input data-popup-open:bg-accent data-popup-open:text-primary"
      >
        Podcast settings
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Positioner
          align="end"
          sideOffset={8}
          collisionPadding={{ bottom: 112, left: 16, right: 16, top: 12 }}
          className="z-50"
        >
          <Popover.Popup className="max-h-(--available-height) w-[min(500px,var(--available-width))] overflow-y-auto overscroll-contain rounded-2xl border bg-card p-4 shadow-xl">
            <div className="flex items-center justify-between gap-3">
              <Popover.Title className="font-heading text-lg font-semibold">
                Settings for {title}
              </Popover.Title>
              <Popover.Close
                aria-label="Close podcast settings"
                className="grid size-10 shrink-0 place-items-center rounded-full hover:bg-secondary"
              >
                <X aria-hidden="true" className="size-5" />
              </Popover.Close>
            </div>
            <fieldset disabled={!canEdit} className="min-w-0 space-y-3">
              {children}
            </fieldset>
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  )
}

const decodeChange = Schema.decodeUnknownSync(Operation.Change)
const speeds = [0.8, 1, 1.2, 1.5, 1.75, 2, 2.5, 3]
const skips = [0, 15, 30, 45, 60, 90, 120]
const thresholds = [0, 10, 30, 60, 120, 300]

function SubscriptionScreen() {
  const { subscriptionId } = Route.useParams()
  const navigate = Route.useNavigate()
  const { episode: selected } = Route.useSearch()
  const id = useId()
  const result = useAtomValue(subscriptionAtom(subscriptionId))
  const subscription = AsyncResult.getOrElse(result, () => null)
  const episodesResult = useAtomValue(
    filterEpisodesAtom(
      JSON.stringify({
        filter: { podcasts: { mode: "include", subscriptionIds: [subscriptionId] } },
        sort: "publishedDesc",
        limit: null
      })
    )
  )
  const paging = usePagedItems(AsyncResult.getOrElse(episodesResult, () => []))
  const episodes = paging.items
  // One step with Undo, like other reversible edits: Undo also returns the Entries that
  // Playlists with Clear on Played let go (the bulk action works that out).
  const runBulk = useAtomSet(bulkActionAtom, { mode: "promise" })
  const confirm = useConfirm()
  const toasts = Toast.useToastManager()
  const [marking, setMarking] = useState(false)
  const markAllPlayed = async () => {
    if (subscription === null || marking || AsyncResult.isInitial(episodesResult)) return
    setMarking(true)
    try {
      const allEpisodes = await paging.all()
      const actions = allEpisodes
        .filter((e) => !e.played)
        .map((e) => ({ _tag: "Played" as const, episodeId: e.id, played: true }))
      if (actions.length === 0) {
        toasts.add({ description: "Every Episode is already Played", timeout: 3000 })
        return
      }
      const again = () => runBulk({ actions, message: `Marked ${subscription.title} Played` })
      // Undo puts focus back here, where the step was taken.
      confirm(
        await again(),
        again,
        () =>
          document.querySelector<HTMLElement>("[data-mark-all]") ??
          document.querySelector<HTMLElement>("[data-podcast-settings]")
      )
    } catch {
      toasts.add({
        description: "Couldn’t load every Episode. Try Mark all Played again.",
        timeout: 4000
      })
    } finally {
      setMarking(false)
    }
  }
  const record = useAtomSet(recordAtom)
  const state = useAppState()
  const unsubscribe = useAtomSet(unsubscribeAtom, { mode: "promise" })
  const subscribe = useAtomSet(subscribeAtom, { mode: "promise" })
  const [changingSubscription, setChangingSubscription] = useState(false)
  const [subscriptionProblem, setSubscriptionProblem] = useState<string | null>(null)
  const wide = useMinWidth("64rem")
  const listScroll = useListScroll()
  const selectedSummary = useMemo(
    () => (selected ? episodes.find((episode) => episode.id === selected) : undefined),
    [episodes, selected]
  )
  const closePanel = useCallback(() => {
    void navigate({ search: {}, resetScroll: false }).then(() => focusEpisodeRow(selected))
  }, [navigate, selected])
  // Remembered on this Device, so a reload or the next podcast keeps it as left.
  const [showSettings, setShowSettingsState] = useState(subscriptionSettingsOpen.get)
  const setShowSettings = (open: boolean) => {
    subscriptionSettingsOpen.set(open)
    setShowSettingsState(open)
  }
  const [checked, setChecked] = useState<ReadonlySet<string>>(new Set())
  useEffect(() => {
    if (!checked.size && !(wide && selected)) return
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return
      if (
        document.querySelector(
          '[data-sheet], [data-podcast-settings][aria-expanded="true"], [role="alertdialog"], [role="menu"]'
        )
      )
        return
      if (checked.size > 0) setChecked(new Set())
      else closePanel()
    }
    document.addEventListener("keydown", onKey)
    return () => document.removeEventListener("keydown", onKey)
  }, [checked.size, closePanel, selected, wide])
  if (AsyncResult.isInitial(result)) return <LoadingRows label="Loading Subscription" />
  if (subscription === null) {
    return (
      <>
        <PageHeader
          narrow
          backOnDesktop
          title="Podcast not found"
          back={{ to: "/library", label: "Library" }}
        />
        <EmptyState title="This podcast isn’t in your Library">
          It may have been unsubscribed, or the link is wrong.{" "}
          <Link to="/library" className="font-medium text-primary underline underline-offset-2">
            See your Library
          </Link>
        </EmptyState>
      </>
    )
  }
  const overrides = subscription.playbackSettings
  const website = subscription.websiteUrl ? feedAddress(subscription.websiteUrl) : null
  const setOverrides = (
    playbackSettings: PlaybackSettings.PlaybackSettingsOverride,
    playedThreshold: number | null = subscription.playedThreshold
  ) =>
    record(
      decodeChange({
        _tag: "SetSubscriptionOverrides",
        subscriptionId,
        playbackSettings,
        playedThreshold
      })
    )
  const withOverride = <K extends keyof PlaybackSettings.PlaybackSettingsOverride>(
    key: K,
    value: PlaybackSettings.PlaybackSettingsOverride[K] | undefined
  ) => {
    const next: Record<string, unknown> = { ...overrides }
    if (value === undefined) delete next[key]
    else next[key] = value
    setOverrides(next as PlaybackSettings.PlaybackSettingsOverride)
  }

  const settingsInHeader = wide && Boolean(selected)
  const podcastActions = (
    <>
      <div className="mt-4 flex flex-wrap gap-2">
        {!settingsInHeader && subscription.subscribed && (
          <RefreshPodcastButton id={subscriptionId} title={subscription.title} />
        )}
        <button
          type="button"
          data-mark-all=""
          // Dimmed, not disabled, once nothing is left: disabling the focused button
          // would drop focus to the page (WKEY-03). Pressed again, it says why.
          disabled={AsyncResult.isInitial(episodesResult)}
          aria-disabled={subscription.unplayed === 0 || marking}
          onClick={() => void markAllPlayed()}
          className="h-10 rounded-full bg-secondary px-4 text-row font-medium hover:bg-input aria-disabled:opacity-60"
        >
          Mark all Played
        </button>
        <SubscriptionButton
          key={subscriptionId}
          title={subscription.title}
          subscribed={subscription.subscribed}
          busy={changingSubscription}
          onSubscribe={async () => {
            setChangingSubscription(true)
            setSubscriptionProblem(null)
            try {
              await subscribe(subscription.feedUrl)
            } catch {
              setSubscriptionProblem(
                `Couldn’t subscribe. ${serverUnavailable} Try again when it’s reachable.`
              )
            } finally {
              setChangingSubscription(false)
            }
          }}
          onUnsubscribe={async () => {
            setChangingSubscription(true)
            setSubscriptionProblem(null)
            const again = async () => {
              await unsubscribe(subscriptionId)
              return {
                message: `Unsubscribed from ${subscription.title}`,
                undo: [],
                // The server retains settings, states, Entries and Positions under stable ids.
                undoAsync: async () => {
                  await subscribe(subscription.feedUrl)
                }
              }
            }
            try {
              confirm(
                await again(),
                again,
                () =>
                  document.querySelector<HTMLElement>("[data-subscription-control]") ??
                  document.querySelector<HTMLElement>("[data-podcast-settings]")
              )
            } catch {
              setSubscriptionProblem(
                `Couldn’t unsubscribe. ${serverUnavailable} Try again when it’s reachable.`
              )
            } finally {
              setChangingSubscription(false)
            }
          }}
        />
      </div>
      {subscriptionProblem && (
        <p role="alert" className="mt-2 text-small text-destructive">
          {subscriptionProblem}
        </p>
      )}
    </>
  )

  const settingsCard = (
    <div
      id={`${id}-settings-card`}
      hidden={!wide && !showSettings}
      className="rounded-xl border bg-card"
    >
      <SettingsRow
        label="Played"
        htmlFor={`${id}-threshold`}
        help="How close to the end counts as finished"
      >
        <select
          id={`${id}-threshold`}
          aria-describedby={`${id}-threshold-help`}
          value={subscription.playedThreshold === null ? "" : String(subscription.playedThreshold)}
          onChange={(event) =>
            setOverrides(overrides, event.target.value === "" ? null : Number(event.target.value))
          }
          className={fieldControl}
        >
          <option value="">Default (30 seconds)</option>
          {thresholds.map((s) => (
            <option key={s} value={s}>
              {s === 0 ? "At the very end" : `Last ${s} seconds`}
            </option>
          ))}
        </select>
      </SettingsRow>
      <SettingsRow label="Speed" htmlFor={`${id}-speed`}>
        <select
          id={`${id}-speed`}
          value={overrides.speed === undefined ? "" : String(overrides.speed)}
          onChange={(event) =>
            withOverride(
              "speed",
              event.target.value === "" ? undefined : Number(event.target.value)
            )
          }
          className={fieldControl}
        >
          <option value="">Default</option>
          {speeds.map((s) => (
            <option key={s} value={s}>
              {s}×
            </option>
          ))}
        </select>
      </SettingsRow>
      <SettingsRow label="Skip intro" htmlFor={`${id}-intro`}>
        <select
          id={`${id}-intro`}
          value={overrides.skipIntro === undefined ? "" : String(overrides.skipIntro)}
          onChange={(event) =>
            withOverride(
              "skipIntro",
              event.target.value === ""
                ? undefined
                : (Number(
                    event.target.value
                  ) as PlaybackSettings.PlaybackSettingsOverride["skipIntro"])
            )
          }
          className={fieldControl}
        >
          <option value="">Default</option>
          {skips.map((s) => (
            <option key={s} value={s}>
              {s === 0 ? "Off" : `${s} seconds`}
            </option>
          ))}
        </select>
      </SettingsRow>
      <SettingsRow label="Skip outro" htmlFor={`${id}-outro`}>
        <select
          id={`${id}-outro`}
          value={overrides.skipOutro === undefined ? "" : String(overrides.skipOutro)}
          onChange={(event) =>
            withOverride(
              "skipOutro",
              event.target.value === ""
                ? undefined
                : (Number(
                    event.target.value
                  ) as PlaybackSettings.PlaybackSettingsOverride["skipOutro"])
            )
          }
          className={fieldControl}
        >
          <option value="">Default</option>
          {skips.map((s) => (
            <option key={s} value={s}>
              {s === 0 ? "Off" : `${s} seconds`}
            </option>
          ))}
        </select>
      </SettingsRow>
      <SettingsRow label="Volume boost" htmlFor={`${id}-boost`}>
        <select
          id={`${id}-boost`}
          value={overrides.volumeBoost === undefined ? "" : String(overrides.volumeBoost)}
          onChange={(event) =>
            withOverride(
              "volumeBoost",
              event.target.value === "" ? undefined : event.target.value === "true"
            )
          }
          className={fieldControl}
        >
          <option value="">Default</option>
          <option value="true">On</option>
          <option value="false">Off</option>
        </select>
      </SettingsRow>
      <AudioFields audio={state?.audioSettings} subscriptionId={subscriptionId} />
    </div>
  )

  return (
    <div
      key={subscriptionId}
      data-list-scroll={listScroll && !wide ? "" : undefined}
      data-pull-to-refresh={checked.size > 0 || !subscription.subscribed ? "blocked" : ""}
      data-refresh-subscription={subscriptionId}
      data-refresh-title={subscription.title}
      className={wide ? "flex h-full flex-col" : undefined}
    >
      <PageHeader
        backOnDesktop
        title={subscription.title}
        back={{ to: "/library", label: "Library" }}
        subtitle={[
          subscription.author,
          `${subscription.episodes} Episodes · ${subscription.unplayed} unplayed`
        ]
          .filter(Boolean)
          .join(" · ")}
        actions={
          checked.size > 0 ? (
            <BulkBar selected={[...checked]} onClear={() => setChecked(new Set())} />
          ) : settingsInHeader ? (
            <div className="flex flex-wrap items-center gap-2">
              {subscription.subscribed && (
                <RefreshPodcastButton id={subscriptionId} title={subscription.title} />
              )}
              <PodcastSettings title={subscription.title}>
                {podcastActions}
                {settingsCard}
              </PodcastSettings>
            </div>
          ) : undefined
        }
      />
      <div className="grid gap-6 px-5 pb-8 md:px-8 lg:min-h-0 lg:flex-1 lg:grid-cols-[minmax(0,1fr)_400px] lg:pb-0 lg:[&>aside]:h-full">
        {!settingsInHeader && (
          <section
            aria-labelledby={`${id}-settings`}
            className={wide ? "overflow-y-auto overscroll-contain pb-8" : undefined}
          >
            <div className="flex items-center gap-4">
              <Artwork url={subscription.artworkUrl} name={subscription.title} size={72} />
              <div className="min-w-0 space-y-2">
                {subscription.description && (
                  <p className="line-clamp-4 text-small text-muted-foreground">
                    {subscription.description}
                  </p>
                )}
                {website && (
                  <a
                    href={website}
                    className="text-small font-medium text-primary underline underline-offset-2"
                  >
                    Podcast Website
                  </a>
                )}
              </div>
            </div>
            {podcastActions}
            {wide ? (
              <h2
                id={`${id}-settings`}
                className="mt-5 pb-1.5 text-xs font-semibold tracking-[0.08em] text-muted-foreground uppercase"
              >
                Settings for this podcast
              </h2>
            ) : (
              // Narrow: the Episodes lead; the settings fold away.
              <h2 id={`${id}-settings`} className="mt-4">
                <button
                  type="button"
                  aria-expanded={showSettings}
                  aria-controls={`${id}-settings-card`}
                  onClick={() => setShowSettings(!showSettings)}
                  className="flex min-h-11 w-full items-center gap-2 rounded-xl px-1 text-left hover:bg-secondary/60"
                >
                  <ChevronRight
                    aria-hidden="true"
                    className={`size-4 shrink-0 text-muted-foreground transition-transform motion-reduce:transition-none ${showSettings ? "rotate-90" : ""}`}
                  />
                  <span className="text-row font-medium">Settings for this podcast</span>
                  <span className="ml-auto text-small text-muted-foreground">
                    Playback settings
                  </span>
                </button>
              </h2>
            )}
            {settingsCard}
          </section>
        )}
        <section
          aria-label="Episodes"
          data-list-scroll={wide ? "" : undefined}
          className="min-w-0 lg:order-first lg:-mx-8 lg:px-2"
        >
          <PullListContents>
            {!AsyncResult.isInitial(episodesResult) && episodes.length === 0 ? (
              <EmptyState title="No Episodes yet">
                New Episodes appear when the podcast publishes.
              </EmptyState>
            ) : (
              <div className="-mx-5 md:-mx-8 lg:mx-0">
                <EpisodeList
                  paging={paging}
                  episodes={episodes}
                  label={`${subscription.title} Episodes`}
                  ready={!AsyncResult.isInitial(episodesResult)}
                  selected={selected}
                  onOpen={(episodeId, how) =>
                    navigate({
                      search: { episode: episodeId },
                      replace: how?.replace ?? false,
                      resetScroll: false
                    })
                  }
                  checked={checked}
                  setChecked={(update) => setChecked((previous) => update(previous))}
                  listScroll={listScroll}
                  showPodcast={false}
                />
              </div>
            )}
          </PullListContents>
        </section>
        {selected && (
          <DetailColumn label="Episode" openOnNarrow onClose={closePanel}>
            <EpisodePanelContent
              episodeId={selected}
              summary={selectedSummary}
              currentSubscriptionId={subscriptionId}
              onClose={closePanel}
            />
          </DetailColumn>
        )}
      </div>
    </div>
  )
}
