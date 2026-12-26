import { Tabs } from "@base-ui/react/tabs"
import { useAtomSet } from "@effect/atom-react"
import {
  Operation,
  PlaybackSettings,
  type PlayChoices,
  PlaylistPlay,
  PlayPlacement,
  State
} from "@podlist/domain"
import { createFileRoute, Link, useNavigate } from "@tanstack/react-router"
import { Schema } from "effect"
import { ChevronRight } from "lucide-react"
import { useEffect, useId, useRef, useState } from "react"
import { localClient } from "#client"
import { useAppState } from "../app/hooks.ts"
import { recordAtom } from "../app/runtime.ts"
import { AutomationSettings } from "../automation/AutomationSettings.tsx"
import { FeedRefreshSettings } from "../components/library/DesktopFeedRefresh.tsx"
import { ExportOpml } from "../components/library/ExportOpml.tsx"
import { OpmlFlow } from "../components/library/OpmlFlow.tsx"
import { LoadingRows } from "../components/lists/ListRow.tsx"
import { AudioFields } from "../components/library/AudioFields.tsx"
import { fieldControl, SettingsRow } from "../components/lists/SettingsRow.tsx"
import { DesktopAppearanceSettings } from "../components/shell/DesktopAppearanceSettings.tsx"
import { DesktopConnectionSettings } from "../components/shell/DesktopConnectionSettings.tsx"
import { desktopBuild } from "../components/shell/DesktopPanes.tsx"
import { showGettingStarted } from "../components/shell/FirstRun.tsx"
import { PageHeader } from "../components/shell/PageHeader.tsx"
import { playChoices, usePlayChoices } from "../lib/playChoices.ts"
import { episodeSwipe, settingsGroup, singleKeyShortcuts } from "../lib/remembered.ts"
import {
  availableGroups,
  isSettingsGroup,
  type SettingsGroup,
  settingsGroups
} from "../lib/settingsGroups.ts"
import {
  hasTouchInput,
  isSwipeAction,
  swipeChoices,
  type SwipeDirection
} from "../lib/swipeActions.ts"
import { useMinWidth } from "../lib/useWide.ts"

// Settings, in the groups every client shares (docs/design/product-behaviour.md): panes on a
// wide screen, and on a narrow one a list that opens a page per group. A podcast's own
// settings can override the global Playback Settings (CONTEXT.md). Changing speed in the
// player affects only the Episode playing; this is where it sticks.

export const Route = createFileRoute("/settings")({
  component: SettingsScreen,
  validateSearch: (
    search: Record<string, unknown>
  ): { readonly group?: SettingsGroup; readonly opml?: true } => ({
    ...(isSettingsGroup(search.group) ? { group: search.group } : {}),
    ...(desktopBuild && search.opml === true ? { opml: true as const } : {})
  })
})

const change = Schema.decodeUnknownSync(Operation.Change)
const speeds = desktopBuild
  ? [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3]
  : [0.8, 1, 1.2, 1.5, 1.75, 2, 2.5, 3]
const skips = [0, 15, 30, 45, 60, 90, 120]
const trashDays = [7, 14, 30, 60, 90]

function SwipeSetting({ direction }: { readonly direction: SwipeDirection }) {
  const id = useId()
  const [action, setAction] = useState(() => episodeSwipe.get(direction))
  return (
    <SettingsRow label={`Swipe ${direction}`} htmlFor={id}>
      <select
        id={id}
        value={action}
        onChange={(event) => {
          const value = event.target.value
          if (!isSwipeAction(value)) return
          episodeSwipe.set(direction, value)
          setAction(value)
        }}
        className={fieldControl}
      >
        {Object.entries(swipeChoices)
          .filter(([value]) => value !== "download" || localClient)
          .map(([value, label]) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
      </select>
    </SettingsRow>
  )
}

const heading = "pb-1.5 text-xs font-semibold tracking-[0.08em] text-muted-foreground uppercase"
const card = "rounded-xl border bg-card"
const rowLink =
  "flex min-h-14 items-center justify-between gap-3 border-b px-4 py-2.5 text-row font-medium last:border-b-0 hover:bg-secondary"

const swipes = () => hasTouchInput() || window.podlistApp?.onTrackpadScroll !== undefined

function SettingsScreen() {
  const state = useAppState()
  const wide = useMinWidth("44rem")
  const navigate = useNavigate()
  const { group, opml } = Route.useSearch()
  if (state === null) return <LoadingRows label="Loading settings" />
  const groups = availableGroups({
    theme: window.podlistApp?.appearance !== undefined,
    swipes: swipes(),
    automation: window.podlistApp?.automation !== undefined
  })
  // Opening an OPML file from the system lands on its preview.
  const asked = opml ? "playlists" : group
  const open = groups.find((candidate) => candidate === asked)
  const width = "max-w-[704px] px-5 pb-10 md:px-8"

  if (!wide) {
    if (open)
      return (
        <>
          <PageHeader title={settingsGroups[open]} back={{ to: "/settings", label: "Settings" }} />
          <div className={width}>
            <GroupPane group={open} state={state} focusOpml={opml === true} />
          </div>
        </>
      )
    return (
      <>
        <PageHeader title="Settings" back={{ to: "/library", label: "Library" }} />
        <nav aria-label="Settings" className={width}>
          <div className={card}>
            {groups.map((item) => (
              <Link key={item} to="/settings" search={{ group: item }} className={rowLink}>
                {settingsGroups[item]}
                <ChevronRight aria-hidden="true" className="size-5 text-muted-foreground" />
              </Link>
            ))}
          </div>
        </nav>
      </>
    )
  }

  const remembered = settingsGroup.get()
  const active = open ?? groups.find((item) => item === remembered) ?? "playback"
  return (
    <>
      <PageHeader title="Settings" />
      <div className={width}>
        <Tabs.Root
          value={active}
          onValueChange={(value) => {
            if (!isSettingsGroup(value)) return
            settingsGroup.set(value)
            void navigate({ to: "/settings", search: { group: value }, replace: true })
          }}
        >
          <Tabs.List
            aria-label="Settings groups"
            className="mb-5 flex flex-wrap gap-1 border-b pb-2"
          >
            {groups.map((item) => (
              <Tabs.Tab
                key={item}
                value={item}
                className="rounded-lg px-3 py-2 text-row font-medium hover:bg-secondary data-[active]:bg-accent data-[active]:text-accent-foreground"
              >
                {settingsGroups[item]}
              </Tabs.Tab>
            ))}
          </Tabs.List>
          {groups.map((item) => (
            <Tabs.Panel key={item} value={item}>
              {item === active && (
                <GroupPane group={item} state={state} focusOpml={opml === true} />
              )}
            </Tabs.Panel>
          ))}
        </Tabs.Root>
      </div>
    </>
  )
}

function GroupPane({
  group,
  state,
  focusOpml
}: {
  readonly group: SettingsGroup
  readonly state: State.State
  readonly focusOpml: boolean
}) {
  switch (group) {
    case "playback":
      return <PlaybackPane state={state} />
    case "playlists":
      return <PlaylistsPane state={state} focusOpml={focusOpml} />
    case "appearance":
      return <AppearancePane />
    case "server":
      return <ServerPane />
    case "automation":
      return <AutomationSettings />
    case "help":
      return <HelpPane />
  }
}

function PlaybackPane({ state }: { readonly state: State.State }) {
  const record = useAtomSet(recordAtom)
  const id = useId()
  const play = usePlayChoices()
  const choose = (choice: PlayChoices.PlayChoices) => {
    const shared = playChoices.set(choice)
    if (shared !== null) record(shared)
  }
  // With an older server they are this Device’s own.
  const here = playChoices.shared() ? "" : " On this Device."
  const settings = state.playbackSettings
  const availableSpeeds =
    desktopBuild && !speeds.includes(settings.speed)
      ? [...speeds, settings.speed].sort((a, b) => a - b)
      : speeds
  const set = (patch: Partial<PlaybackSettings.PlaybackSettings>) =>
    record(
      change({
        _tag: "SetPlaybackSettings",
        settings: Schema.encodeSync(PlaybackSettings.PlaybackSettings)(
          new PlaybackSettings.PlaybackSettings({ ...settings, ...patch })
        )
      })
    )
  return (
    <div className="space-y-6">
      <div className={card}>
        <SettingsRow
          label="Play puts an Episode"
          htmlFor={`${id}-place`}
          help={`When you play outside a Playlist.${here}`}
        >
          <select
            id={`${id}-place`}
            aria-describedby={`${id}-place-help`}
            value={play.playPlacement}
            onChange={(event) => {
              if (!PlayPlacement.isPlayPlacement(event.target.value)) return
              choose({ playPlacement: event.target.value })
            }}
            className={fieldControl}
          >
            <option value="beforeCurrent">Before the current Episode</option>
            <option value="top">At the top of the Playlist</option>
          </select>
        </SettingsRow>
        <SettingsRow
          label="Playing from a Playlist"
          htmlFor={`${id}-row-play`}
          help={`Play from here and Up Next always keep the order.${here}`}
        >
          <select
            id={`${id}-row-play`}
            aria-describedby={`${id}-row-play-help`}
            value={play.playlistPlay}
            onChange={(event) => {
              if (!PlaylistPlay.isPlaylistPlay(event.target.value)) return
              choose({ playlistPlay: event.target.value })
            }}
            className={fieldControl}
          >
            <option value="keep">Keeps the order</option>
            <option value="beforeCurrent">Moves it before the current Episode</option>
            <option value="top">Moves it to the top</option>
          </select>
        </SettingsRow>
        <SettingsRow label="Speed" htmlFor={`${id}-speed`} help="A podcast’s own speed comes first">
          <select
            id={`${id}-speed`}
            aria-describedby={`${id}-speed-help`}
            value={String(settings.speed)}
            onChange={(event) => set({ speed: Number(event.target.value) })}
            className={fieldControl}
          >
            {availableSpeeds.map((s) => (
              <option key={s} value={s}>
                {s}×
              </option>
            ))}
          </select>
        </SettingsRow>
        <SettingsRow label="Skip intro" htmlFor={`${id}-intro`}>
          <select
            id={`${id}-intro`}
            value={String(settings.skipIntro)}
            onChange={(event) =>
              set({
                skipIntro: Number(
                  event.target.value
                ) as PlaybackSettings.PlaybackSettings["skipIntro"]
              })
            }
            className={fieldControl}
          >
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
            value={String(settings.skipOutro)}
            onChange={(event) =>
              set({
                skipOutro: Number(
                  event.target.value
                ) as PlaybackSettings.PlaybackSettings["skipOutro"]
              })
            }
            className={fieldControl}
          >
            {skips.map((s) => (
              <option key={s} value={s}>
                {s === 0 ? "Off" : `${s} seconds`}
              </option>
            ))}
          </select>
        </SettingsRow>
        <SettingsRow
          label="Resume with context"
          htmlFor={`${id}-context`}
          help={`Replay a few seconds after a longer pause.${here}`}
        >
          <select
            className={fieldControl}
            id={`${id}-context`}
            aria-describedby={`${id}-context-help`}
            value={String(play.resumeContext)}
            onChange={(event) => {
              choose({ resumeContext: event.target.value === "true" })
            }}
          >
            <option value="false">Off</option>
            <option value="true">On</option>
          </select>
        </SettingsRow>
      </div>
      <section aria-labelledby={`${id}-sound`}>
        <h2 id={`${id}-sound`} className={heading}>
          Sound
        </h2>
        <div className={card}>
          <SettingsRow label="Volume boost" htmlFor={`${id}-boost`} help="Evens out quiet voices">
            <select
              id={`${id}-boost`}
              aria-describedby={`${id}-boost-help`}
              value={String(settings.volumeBoost)}
              onChange={(event) => set({ volumeBoost: event.target.value === "true" })}
              className={fieldControl}
            >
              <option value="false">Off</option>
              <option value="true">On</option>
            </select>
          </SettingsRow>
          <AudioFields audio={state.audioSettings} />
        </div>
      </section>
    </div>
  )
}

function PlaylistsPane({
  state,
  focusOpml
}: {
  readonly state: State.State
  readonly focusOpml: boolean
}) {
  const record = useAtomSet(recordAtom)
  const id = useId()
  const section = useRef<HTMLElement>(null)
  useEffect(() => {
    if (focusOpml) section.current?.focus()
  }, [focusOpml])
  return (
    <div className="space-y-6">
      <div className={card}>
        <SettingsRow label="Keep deleted Playlists" htmlFor={`${id}-days`}>
          <select
            id={`${id}-days`}
            value={String(State.trashDaysOf(state))}
            onChange={(event) =>
              record(change({ _tag: "SetTrashDays", days: Number(event.target.value) }))
            }
            className={fieldControl}
          >
            {trashDays.map((d) => (
              <option key={d} value={d}>
                {d} days
              </option>
            ))}
          </select>
        </SettingsRow>
        <FeedRefreshSettings
          minutes={State.feedRefreshMinutesOf(state)}
          onChange={(minutes) => record(change({ _tag: "SetFeedRefreshInterval", minutes }))}
        />
      </div>
      <section
        aria-label="OPML import and export"
        ref={section}
        tabIndex={desktopBuild ? -1 : undefined}
      >
        <h2 className={heading}>Import and export (OPML)</h2>
        <OpmlFlow />
        <ExportOpml />
      </section>
    </div>
  )
}

function AppearancePane() {
  const id = useId()
  return (
    <div className="space-y-6">
      <DesktopAppearanceSettings />
      {swipes() && (
        <section aria-labelledby={`${id}-swipes`}>
          <h2 id={`${id}-swipes`} className={heading}>
            Episode swipes
          </h2>
          <div className={card}>
            <SwipeSetting direction="right" />
            <SwipeSetting direction="left" />
          </div>
        </section>
      )}
    </div>
  )
}

function ServerPane() {
  if (desktopBuild) return <DesktopConnectionSettings />
  return (
    <div className={card}>
      <a className={`${rowLink} text-primary`} href="/devices">
        Manage devices and server access
      </a>
    </div>
  )
}

function HelpPane() {
  const id = useId()
  const navigate = useNavigate()
  const [singleKeys, setSingleKeys] = useState(singleKeyShortcuts.get)
  return (
    <div className="space-y-6">
      <div className={card}>
        <SettingsRow
          label="Getting started"
          htmlFor={`${id}-start`}
          help="What Views and Playlists are for, and adding podcasts"
        >
          <button
            id={`${id}-start`}
            aria-describedby={`${id}-start-help`}
            type="button"
            aria-label="Show getting started"
            onClick={() => showGettingStarted((to) => navigate({ to }))}
            className="h-10 w-full rounded-full bg-secondary px-4 text-row font-medium hover:bg-input active:bg-input/70"
          >
            Show getting started
          </button>
        </SettingsRow>
        <Link to="/listening-stats" className={rowLink}>
          Listening stats
          <ChevronRight aria-hidden="true" className="size-5 text-muted-foreground" />
        </Link>
      </div>
      {/* Not on a touch phone, where there are no keys to press (CLARITY). */}
      <section
        aria-labelledby={`${id}-keyboard`}
        className="[@media(max-width:47.99rem)_and_(hover:none)]:hidden"
      >
        <h2 id={`${id}-keyboard`} className={heading}>
          Keyboard
        </h2>
        <div className={card}>
          <label className="flex min-h-14 items-start gap-3 px-4 py-2.5">
            <input
              type="checkbox"
              checked={singleKeys}
              onChange={(event) => {
                singleKeyShortcuts.set(event.target.checked)
                setSingleKeys(event.target.checked)
              }}
              className="mt-1 size-4 accent-primary"
            />
            <span>
              <span className="block text-row font-medium">Single-key shortcuts</span>
              <span className="block text-small text-muted-foreground">
                / opens Search and Space plays or pauses, outside text fields. On this Device.
              </span>
            </span>
          </label>
        </div>
      </section>
    </div>
  )
}
