import { useAtomRefresh, useAtomSet, useAtomValue } from "@effect/atom-react"
import type { Playlist } from "@podlist/domain"
import { Link } from "@tanstack/react-router"
import { AsyncResult } from "effect/reactivity"
import { Check, ListEnd, ListStart, Pause, Play, Plus, Share, Star } from "lucide-react"
import type * as React from "react"
import { memo, type ReactNode, useMemo, useState } from "react"
import { episodeDetailAtom, type ViewEpisode } from "../../app/data.ts"
import { nextLastTargetAtom } from "../../app/episodeActions.ts"
import { nextLastPlaylist, useAppState, useCanEdit, useNowPlayingValue } from "../../app/hooks.ts"
import { downloadAtom, playbackAtom } from "../../app/runtime.ts"
import { chapterAt, type PlayerChapter } from "../../lib/chapters.ts"
import { feedAddress } from "../../lib/podListLink.ts"
import { episodeLink } from "../../lib/share.ts"
import { type NotePart, showNotes } from "../../lib/showNotes.ts"
import { formatLength, formatPublished, formatTime } from "../../lib/time.ts"
import { useMinWidth } from "../../lib/useWide.ts"
import type { NowPlaying } from "../../playback/Playback.ts"
import { useCopyEpisodeLink } from "../feedback/useCopyLink.ts"
import { Artwork } from "../shell/Artwork.tsx"
import { AddToPlaylist } from "./AddToPlaylist.tsx"
import { DownloadButton, useDownloadStatus } from "./DownloadButton.tsx"
import { PodcastLink } from "./PodcastLink.tsx"
import { useEpisodeActions } from "./useEpisodeActions.ts"

// An Episode in full (docs/design/ui-layout.md): artwork, podcast, title and facts; one
// action row with Play in the middle (Played · Play · Add · Star); each Playlist it is
// in, with that Entry's own Position; Chapters; show notes. A phone screen, a panel
// beside a View on the desktop, and a page in the Now Playing drawer.

type Tone = "light" | "dark"

const tones = {
  light: {
    muted: "text-muted-foreground",
    action: "bg-secondary text-foreground hover:bg-input active:bg-input/70",
    row: "hover:bg-secondary",
    current: "bg-accent",
    rule: "border-border",
    played: "text-positive",
    starred: "text-star"
  },
  dark: {
    muted: "text-player-muted",
    action:
      "bg-player-track text-player-foreground hover:bg-player-track/80 active:bg-player-track/60",
    row: "hover:bg-player-track",
    current: "bg-player-track",
    rule: "border-player-track",
    // Lighter on the dark player, for contrast (APPEAR-04).
    played: "text-[#86d9ab]",
    starred: "text-[#f2c46b]"
  }
} as const

function Action({
  label,
  pressed,
  onClick,
  className,
  children,
  buttonProps
}: {
  readonly label: string
  readonly pressed?: boolean
  readonly onClick?: () => void
  readonly className: string
  readonly children: ReactNode
  readonly buttonProps?: React.ComponentProps<"button">
}) {
  const canEdit = useCanEdit()
  return (
    <button
      type="button"
      disabled={!canEdit && label !== "Pause" && label !== "Play"}
      data-action=""
      {...buttonProps}
      aria-pressed={buttonProps ? undefined : pressed}
      onClick={onClick ?? buttonProps?.onClick}
      // The phone's five share one row (Play in the middle); wider panels keep 80 px each.
      // A column in rem, so it widens with the label as text grows (WTYPE-02).
      className={`flex w-[4.25rem] max-w-full flex-col items-center gap-1.5 text-center text-small font-medium break-words ${className}`}
    >
      {children}
      {label}
    </button>
  )
}

// The action row's two shapes; the break points are the width of every action in one row:
// 5 × 4.25rem = 21.25rem (the columns are their own gaps, so the five fit a phone and the
// panel beside a View), and 7 × 4.25rem + 6 × 0.25rem gaps = 31.25rem. Under them, Play's
// own row, then 4 (17rem) or 2 across, or 3 (13.25rem) or 2. The seven in one row (the
// desktop Episode page) start at the header's edge, under the artwork.
const noChapters: ReadonlyArray<PlayerChapter> = []
const rowOfFive =
  "grid grid-cols-2 justify-items-center gap-y-4 @min-[17rem]:grid-cols-4 @min-[21.25rem]:flex @min-[21.25rem]:items-start @min-[21.25rem]:justify-center"
const playOfFive = "col-span-full order-first @min-[21.25rem]:order-none"
const rowOfSeven =
  "grid grid-cols-2 justify-items-center gap-x-1 gap-y-4 @min-[13.25rem]:grid-cols-3 @min-[31.25rem]:flex @min-[31.25rem]:items-start @min-[31.25rem]:justify-start"
const playOfSeven = "col-span-full order-first @min-[31.25rem]:order-none"

const ShowNotesSection = memo(function ShowNotesSection({
  notes,
  tone
}: {
  readonly notes: ReadonlyArray<ReadonlyArray<NotePart>>
  readonly tone: Tone
}) {
  const t = tones[tone]
  return (
    <section className="mt-8">
      <h3 className={`text-xs font-semibold tracking-[0.08em] uppercase ${t.muted}`}>Show notes</h3>
      <div className="mt-2 max-w-prose space-y-3 text-row leading-relaxed whitespace-pre-line">
        {notes.length > 0 ? (
          notes.map((parts, paragraph) => (
            // oxlint-disable-next-line react/no-array-index-key -- Immutable parsed feed text.
            <p key={paragraph}>
              {parts.map((part, index) =>
                part.href ? (
                  <a
                    // oxlint-disable-next-line react/no-array-index-key -- Immutable parsed feed text.
                    key={index}
                    href={part.href}
                    target="_blank"
                    rel="noopener noreferrer"
                    className={`break-words underline underline-offset-2 ${tone === "dark" ? "text-progress" : "text-primary"}`}
                  >
                    {part.text}
                  </a>
                ) : (
                  part.text
                )
              )}
            </p>
          ))
        ) : (
          <p className={t.muted}>None.</p>
        )}
      </div>
    </section>
  )
})

export const EpisodeDetail = memo(function EpisodeDetail({
  episodeId,
  summary,
  tone = "light",
  heading: Heading = "h2",
  onPlay,
  onOpenPodcast
}: {
  readonly episodeId: string
  /** Already loaded list facts; never show a previous row while the detail is pending. */
  readonly summary?: ViewEpisode | undefined
  readonly tone?: Tone
  /** h1 on the Episode's own screen; h2 in a panel beside a list. */
  readonly heading?: "h1" | "h2"
  /** Called after playback starts from here (the drawer returns to its main page). */
  readonly onPlay?: () => void
  readonly onOpenPodcast?: () => void
}) {
  const t = tones[tone]
  const result = useAtomValue(episodeDetailAtom(episodeId))
  const refresh = useAtomRefresh(episodeDetailAtom(episodeId))
  const fetched = AsyncResult.getOrElse(result, () => null)
  const row = summary?.id === episodeId ? summary : null
  const detail = AsyncResult.getOrElse(result, () => row)
  const state = useAppState()
  const chosenTarget = useAtomValue(nextLastTargetAtom)
  const loaded = useNowPlayingValue((now) => now?.episodeId === episodeId)
  const playing = useNowPlayingValue((now) => now?.episodeId === episodeId && now.playing)
  const description = fetched?.description ?? ""
  const notes = useMemo(() => showNotes(description), [description])
  const act = useEpisodeActions()
  const control = useAtomSet(playbackAtom)
  const downloadStatus = useDownloadStatus(episodeId)
  const runDownload = useAtomSet(downloadAtom)
  const [adding, setAdding] = useState(false)
  // Next and Last join the row on the Episode's own page on a wide screen. Beside a View the
  // panel keeps the five in one row, as the phone and the player do; the list's rows have
  // Next and Last.
  const seven = useMinWidth("64rem") && tone === "light" && Heading === "h1"
  const target = useMemo(
    () => (seven ? nextLastPlaylist(state, chosenTarget) : undefined),
    [seven, state, chosenTarget]
  )
  const copyLink = useCopyEpisodeLink()
  const playlists = useMemo(
    () =>
      state?.playlists.flatMap((p) => {
        const entry = p.entries.find((e) => e.episodeId === episodeId)
        return entry ? [{ playlist: p, entry }] : []
      }) ?? [],
    [state?.playlists, episodeId]
  )

  if (AsyncResult.isInitial(result) && !detail) {
    // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Keep the live region on its existing layout wrapper.
    return <div role="status" aria-label="Loading Episode" className="h-40" />
  }
  if (detail === null) {
    // The tab names it too (BROWSER-03), on the Episode's own screen.
    if (Heading === "h1") document.title = "Episode not found · PodList"
    return (
      <div className={`px-5 py-8 text-center ${t.muted}`}>
        <Heading className="font-medium text-foreground">Episode not found</Heading>
        <p className="mt-1.5">
          This Episode isn’t in your Library: its podcast may have been unsubscribed, or the link is
          wrong.
        </p>
        {/* A way on (COPY-03). */}
        <Link
          to="/views"
          className="mt-3 inline-block font-medium text-primary underline underline-offset-2"
        >
          See your Views
        </Link>
      </div>
    )
  }
  const episodeState = state?.episodeStates[episodeId]
  const played = episodeState ? episodeState.played != null : (row?.played ?? false)
  const starred = episodeState?.starred ?? row?.starred ?? false
  const website = fetched?.websiteUrl ? feedAddress(fetched.websiteUrl) : null
  const facts = [
    formatPublished(detail.published),
    ...(detail.duration ? [formatLength(detail.duration)] : []),
    ...(played ? ["Played"] : [])
  ].join(" · ")
  // A transparent edge that forced colours draw, round like the circle.
  const iconCircle = `grid size-12 place-items-center rounded-full border border-transparent ${t.action}`

  return (
    // As wide as its header and actions, so Resume sits by its Playlist on a wide screen.
    // The forms' column: 640 px of content (with the page's 32 px gutters) on desktop.
    <article className={`max-w-[704px] px-5 pb-10 ${Heading === "h1" ? "md:px-8" : ""}`}>
      <div className="flex items-start gap-4">
        <Artwork url={detail.artworkUrl} name={detail.podcast} size={96} />
        <div className="min-w-0">
          <p className={`text-small ${t.muted}`}>
            <PodcastLink
              podcast={detail.podcast}
              subscriptionId={detail.subscriptionId}
              onClick={
                onOpenPodcast &&
                ((event) => {
                  if (
                    event.button === 0 &&
                    !event.metaKey &&
                    !event.ctrlKey &&
                    !event.shiftKey &&
                    !event.altKey
                  ) {
                    onOpenPodcast()
                  }
                })
              }
            />
          </p>
          <Heading
            tabIndex={-1}
            // As large as other screens' titles on the Episode's own screen; smaller in a panel.
            className={`mt-1 font-heading font-semibold outline-none ${Heading === "h1" ? "text-title leading-tight md:text-3xl" : "text-xl leading-snug"}`}
          >
            {detail.title}
          </Heading>
          <p className={`mt-1.5 text-small ${t.muted}`}>{facts}</p>
          {/* The Episode's link: the system share sheet where there is one, else copied. */}
          <button
            type="button"
            onClick={async () => {
              const url = await episodeLink(episodeId)
              if (navigator.share) {
                await navigator.share({ title: detail.title, url }).catch(() => undefined)
              } else void copyLink(episodeId)
            }}
            className={`mt-2 -ml-2 inline-flex h-9 items-center gap-1.5 rounded-full px-2 text-small font-medium ${t.row}`}
          >
            <Share aria-hidden="true" className="size-4" />
            Share
          </button>
          {website && (
            <a href={website} className="ml-2 text-small font-medium underline underline-offset-2">
              Episode Website
            </a>
          )}
        </div>
      </div>

      {/* Played · Download · (Next) · Play · (Last) · Add · Star, Play in the middle
          (docs/design/ui-layout.md). One row when they all fit at the text's size; otherwise
          Play takes a row of its own, centred, with the rest evenly under it (2 + 2, 4, or
          3 + 3), never one left alone (WTYPE-02). Measured in rem, so text size counts. */}
      <div className="@container mt-6">
        <div className={seven ? rowOfSeven : rowOfFive}>
          <Action
            label="Played"
            pressed={played}
            onClick={() => void act({ _tag: "Played", episodeId, played: !played })}
            className=""
          >
            {/* Pressed: the icon takes the colour and a ring; the label stays readable. */}
            <span className={`${iconCircle} ${played ? `${t.played} ring-2 ring-current` : ""}`}>
              <Check aria-hidden="true" className="size-5" />
            </span>
          </Action>
          <DownloadButton
            episodeId={episodeId}
            status={downloadStatus}
            run={runDownload}
            renderButton={({ icon, label, pressed, onClick, buttonProps }) => (
              <Action
                label={
                  label.startsWith("Stop")
                    ? "Stop"
                    : label.startsWith("Download failed")
                      ? "Try again"
                      : label
                }
                pressed={pressed}
                {...(onClick ? { onClick } : {})}
                {...(buttonProps ? { buttonProps } : {})}
                className=""
              >
                <span
                  aria-hidden="true"
                  className={`${iconCircle} ${pressed ? "ring-2 ring-current" : ""}`}
                >
                  {icon}
                </span>
              </Action>
            )}
          />
          {seven && (
            <span className="contents">
              <Action
                label="Next"
                onClick={() =>
                  target &&
                  void act({ _tag: "Add", episodeId, playlistId: target.id, placement: "next" })
                }
                className=""
              >
                <span className={iconCircle}>
                  <ListStart aria-hidden="true" className="size-5" />
                </span>
              </Action>
            </span>
          )}
          <Action
            // Play and Pause, as the player and the Playlist row say (not "Playing").
            label={playing ? "Pause" : "Play"}
            onClick={() => {
              if (!loaded) void act({ _tag: "PlayNow", episodeId })
              else control({ _tag: "toggle" })
              if (!playing) onPlay?.()
            }}
            className={seven ? playOfSeven : playOfFive}
          >
            <span className="grid size-12 place-items-center rounded-full border border-transparent bg-primary text-primary-foreground hover:bg-primary/90 active:bg-primary/80">
              {playing ? (
                <Pause aria-hidden="true" className="size-5 fill-current" />
              ) : (
                <Play aria-hidden="true" className="size-5 translate-x-px fill-current" />
              )}
            </span>
          </Action>
          {seven && (
            <span className="contents">
              <Action
                label="Last"
                onClick={() =>
                  target &&
                  void act({ _tag: "Add", episodeId, playlistId: target.id, placement: "last" })
                }
                className=""
              >
                <span className={iconCircle}>
                  <ListEnd aria-hidden="true" className="size-5" />
                </span>
              </Action>
            </span>
          )}

          <Action label="Add" onClick={() => setAdding(true)} className="">
            <span className={iconCircle}>
              <Plus aria-hidden="true" className="size-5" />
            </span>
          </Action>
          <Action
            label="Star"
            pressed={starred}
            onClick={() => void act({ _tag: "Star", episodeId, starred: !starred })}
            className=""
          >
            <span className={`${iconCircle} ${starred ? `${t.starred} ring-2 ring-current` : ""}`}>
              <Star aria-hidden="true" className={`size-5 ${starred ? "fill-current" : ""}`} />
            </span>
          </Action>
        </div>
      </div>

      {fetched && playlists.length > 0 && (
        <section className="mt-8">
          <h3 className={`text-xs font-semibold tracking-[0.08em] uppercase ${t.muted}`}>
            In your Playlists
          </h3>
          <ul className="mt-2">
            {playlists.map(({ playlist, entry }) => (
              <PlaylistPosition
                key={playlist.id}
                playlist={playlist}
                entry={entry}
                duration={detail.duration}
                tone={tone}
                onPlay={onPlay}
              />
            ))}
          </ul>
        </section>
      )}

      {/* Above the show notes, which arrive with the Episode. Only Chapters already found:
          finding them is a request to the publisher, made when the Episode plays or downloads. */}
      {fetched &&
        (loaded ? (
          <PlayingChapters tone={tone} />
        ) : (
          <ChapterList chapters={fetched.storedChapters} loaded={false} tone={tone} />
        ))}

      {!fetched ? (
        <div className={`mt-8 text-row ${t.muted}`}>
          {AsyncResult.isFailure(result) ? (
            <p>
              Couldn’t load Episode details.{" "}
              <button type="button" onClick={refresh} className="underline">
                Try again
              </button>
            </p>
          ) : (
            // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Keep the live region styled as a paragraph.
            <p role="status">Loading Episode details…</p>
          )}
        </div>
      ) : (
        <ShowNotesSection notes={notes} tone={tone} />
      )}

      {adding && (
        <AddToPlaylist
          episode={{ id: episodeId, title: detail.title }}
          open={adding}
          onOpenChange={setAdding}
        />
      )}
    </article>
  )
})

/** Only this row needs the live Position written by the media element. */
const PlaylistPosition = memo(function PlaylistPosition({
  playlist,
  entry,
  duration,
  tone,
  onPlay
}: {
  readonly playlist: Playlist.Playlist
  readonly entry: Playlist.Entry
  readonly duration: number | null
  readonly tone: Tone
  readonly onPlay: (() => void) | undefined
}) {
  const { episodeId } = entry
  const control = useAtomSet(playbackAtom)
  const t = tones[tone]
  const isLive = (now: NowPlaying | null) =>
    now !== null && now.episodeId === episodeId && now.playlistId === playlist.id
  const live = useNowPlayingValue(isLive)
  const playing = useNowPlayingValue((now) => isLive(now) && now?.playing === true)
  const started = useNowPlayingValue(
    (now) => (isLive(now) ? (now?.position ?? 0) : entry.position) > 0
  )
  const time = useNowPlayingValue((now) =>
    formatTime(isLive(now) ? (now?.position ?? 0) : entry.position)
  )
  const stamp = `${time}${duration ? ` of ${formatTime(duration)}` : ""}`
  return (
    <li className={`flex min-h-14 items-center gap-3 border-b py-2 last:border-b-0 ${t.rule}`}>
      <span className="min-w-0 flex-1">
        <span className="block text-row font-medium">{playlist.name}</span>
        <span className={`block text-small ${t.muted}`}>
          {playing ? `Playing · ${stamp}` : started ? `At ${stamp}` : "Not started"}
        </span>
      </span>
      <button
        type="button"
        onClick={() => {
          if (live) control({ _tag: "toggle" })
          else {
            control({ _tag: "playEntry", playlistId: playlist.id, episodeId })
            onPlay?.()
          }
        }}
        className={`h-10 rounded-full px-4 text-row font-semibold ${t.action}`}
      >
        {playing ? "Pause" : started ? "Resume" : "Play"}
      </button>
    </li>
  )
})

/** The player already has the loaded Episode's Chapters; asking again would repeat its request. */
function PlayingChapters({ tone }: { readonly tone: Tone }) {
  const chapters = useNowPlayingValue((now) => now?.chapters ?? noChapters)
  return <ChapterList chapters={chapters} loaded tone={tone} />
}

const ChapterList = memo(function ChapterList({
  chapters,
  loaded,
  tone
}: {
  readonly chapters: ReadonlyArray<PlayerChapter>
  /** Seekable, with the playing Chapter marked, while this Episode is loaded. */
  readonly loaded: boolean
  readonly tone: Tone
}) {
  const t = tones[tone]
  const control = useAtomSet(playbackAtom)
  const playingChapter = useNowPlayingValue((now) =>
    loaded && now ? chapterAt(chapters, now.position) : -1
  )
  if (chapters.length === 0) return null
  return (
    <section className="mt-8">
      <h3 className={`text-xs font-semibold tracking-[0.08em] uppercase ${t.muted}`}>Chapters</h3>
      <ol className="mt-2">
        {chapters.map((c, i) => (
          <li key={c.start}>
            {loaded ? (
              <button
                type="button"
                aria-current={i === playingChapter ? "true" : undefined}
                onClick={() => control({ _tag: "seek", seconds: c.start })}
                className={`flex min-h-11 w-full items-center gap-3 rounded-lg px-2 text-left ${t.row} ${i === playingChapter ? t.current : ""}`}
              >
                <span
                  className={`min-w-14 shrink-0 text-small whitespace-nowrap tabular-nums ${t.muted}`}
                >
                  {formatTime(c.start)}
                </span>
                <span className="text-row">{c.title}</span>
              </button>
            ) : (
              <div className="flex min-h-11 items-center gap-3 px-2">
                <span
                  className={`min-w-14 shrink-0 text-small whitespace-nowrap tabular-nums ${t.muted}`}
                >
                  {formatTime(c.start)}
                </span>
                <span className="text-row">{c.title}</span>
              </div>
            )}
          </li>
        ))}
      </ol>
    </section>
  )
})
