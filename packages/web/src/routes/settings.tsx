import { Tabs } from "@base-ui/react/tabs"
import { useAtomSet } from "@effect/atom-react"
import { Operation, PlaybackSettings, PlayPlacement, State } from "@podlist/domain"
import { createFileRoute, Link, useNavigate } from "@tanstack/react-router"
import { Schema } from "effect"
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
import {
  desktopSettingsPane,
  episodeSwipe,
  playPlacement,
  resumeContext,
  singleKeyShortcuts
} from "../lib/remembered.ts"
import {
  hasTouchInput,
  isSwipeAction,
  swipeChoices,
  type SwipeDirection
} from "../lib/swipeActions.ts"

// Settings (CONTEXT.md › Playback Settings, Trash): the global Playback Settings, which a
// podcast's own settings can override, and how long the Trash keeps deleted Playlists.
// Changing speed in the player affects only the Episode playing; this is where it sticks.

export const Route = createFileRoute("/settings")({
  component: SettingsScreen,
  validateSearch: (search: Record<string, unknown>) =>
    desktopBuild && search.opml === true ? { opml: true as const } : {}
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

function SettingsScreen() {
  const state = useAppState()
  const record = useAtomSet(recordAtom)
  const id = useId()
  const navigate = useNavigate()
  const section = useRef<HTMLElement>(null)
  const { opml } = Route.useSearch()
  const [pane, setPane] = useState(desktopSettingsPane.get)
  const activePane = opml ? "general" : pane
  const loaded = state !== null
  useEffect(() => {
    if (opml && loaded) section.current?.focus()
  }, [opml, loaded])
  const [place, setPlace] = useState(playPlacement.get)
  const [replay, setReplay] = useState(resumeContext.get)
  const [singleKeys, setSingleKeys] = useState(singleKeyShortcuts.get)
  if (state === null) return <LoadingRows label="Loading settings" />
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
  const heading = "pb-1.5 text-xs font-semibold tracking-[0.08em] text-muted-foreground uppercase"
  const general = (
    <div className="space-y-6">
      <Link
        to="/listening-stats"
        className="flex min-h-14 items-center rounded-xl border bg-card px-4 py-3 font-medium hover:bg-secondary"
      >
        Listening stats
      </Link>
      <section aria-labelledby={`${id}-playback`}>
        <h2 id={`${id}-playback`} className={heading}>
          Playback
        </h2>
        <div className="rounded-xl border bg-card">
          <SettingsRow
            label="Play puts an Episode"
            htmlFor={`${id}-place`}
            help="Playing from the Playlist itself keeps its order. On this Device."
          >
            <select
              id={`${id}-place`}
              aria-describedby={`${id}-place-help`}
              value={place}
              onChange={(event) => {
                if (!PlayPlacement.isPlayPlacement(event.target.value)) return
                playPlacement.set(event.target.value)
                setPlace(playPlacement.get())
              }}
              className={fieldControl}
            >
              <option value="beforeCurrent">Before the current Episode</option>
              <option value="top">At the top of the Playlist</option>
            </select>
          </SettingsRow>
          <SettingsRow
            label="Speed"
            htmlFor={`${id}-speed`}
            help="A podcast’s own speed comes first"
          >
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
          <SettingsRow
            label="Resume with context"
            htmlFor={`${id}-context`}
            help="Replay a few seconds after a longer pause on this device."
          >
            <select
              className={fieldControl}
              id={`${id}-context`}
              aria-describedby={`${id}-context-help`}
              value={String(replay)}
              onChange={(event) => {
                resumeContext.set(event.target.value === "true")
                setReplay(resumeContext.get())
              }}
            >
              <option value="false">Off</option>
              <option value="true">On</option>
            </select>
          </SettingsRow>
        </div>
      </section>
      {(hasTouchInput() || window.podlistApp?.onTrackpadScroll) && (
        <section aria-labelledby={`${id}-swipes`}>
          <h2 id={`${id}-swipes`} className={heading}>
            Episode swipe actions
          </h2>
          <div className="rounded-xl border bg-card">
            <SwipeSetting direction="right" />
            <SwipeSetting direction="left" />
          </div>
        </section>
      )}
      <section aria-labelledby={`${id}-trash`}>
        <h2 id={`${id}-trash`} className={heading}>
          Trash
        </h2>
        <div className="rounded-xl border bg-card">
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
        </div>
      </section>
      {/* Not on a touch phone, where there are no keys to press (CLARITY). */}
      <section
        aria-labelledby={`${id}-keyboard`}
        className="[@media(max-width:47.99rem)_and_(hover:none)]:hidden"
      >
        <h2 id={`${id}-keyboard`} className={heading}>
          Keyboard
        </h2>
        <div className="rounded-xl border bg-card">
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
      <section
        aria-label="OPML import and export"
        ref={section}
        tabIndex={desktopBuild ? -1 : undefined}
      >
        <h2 className={heading}>Import and export (OPML)</h2>
        <OpmlFlow />
        <ExportOpml />
      </section>
      {desktopBuild && <DesktopAppearanceSettings heading={heading} />}
      <FeedRefreshSettings
        heading={heading}
        minutes={State.feedRefreshMinutesOf(state)}
        onChange={(minutes) => record(change({ _tag: "SetFeedRefreshInterval", minutes }))}
      />
      {desktopBuild && <DesktopConnectionSettings heading={heading} />}
      {!desktopBuild && (
        <section aria-labelledby={`${id}-devices`}>
          <h2 id={`${id}-devices`} className={heading}>
            Devices
          </h2>
          <a className="block rounded-xl border bg-card px-4 py-3 text-primary" href="/devices">
            Manage devices and server access
          </a>
        </section>
      )}
      {!desktopBuild && <AutomationSettings />}
      <section aria-labelledby={`${id}-help`}>
        <h2 id={`${id}-help`} className={heading}>
          Help
        </h2>
        <div className="rounded-xl border bg-card">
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
        </div>
      </section>
    </div>
  )
  const tabClass =
    "rounded-lg px-3 py-2 text-row font-medium hover:bg-secondary data-[active]:bg-accent data-[active]:text-accent-foreground"
  return (
    <>
      <PageHeader title="Settings" back={{ to: "/library", label: "Library" }} />
      <div className="max-w-[704px] px-5 pb-10 md:px-8">
        {desktopBuild ? (
          <Tabs.Root
            value={activePane}
            onValueChange={(value) => {
              if (value !== "general" && value !== "automation") return
              desktopSettingsPane.set(value)
              setPane(value)
              if (opml) void navigate({ to: "/settings", search: {}, replace: true })
            }}
          >
            <Tabs.List aria-label="Settings panes" className="mb-5 flex gap-1 border-b pb-2">
              <Tabs.Tab value="general" className={tabClass}>
                General
              </Tabs.Tab>
              <Tabs.Tab value="automation" className={tabClass}>
                Automation
              </Tabs.Tab>
            </Tabs.List>
            <Tabs.Panel value="general">{general}</Tabs.Panel>
            <Tabs.Panel value="automation">
              <AutomationSettings />
            </Tabs.Panel>
          </Tabs.Root>
        ) : (
          general
        )}
      </div>
    </>
  )
}
