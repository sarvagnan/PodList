import { useAtomValue } from "@effect/atom-react"
import { Listening } from "@podlist/domain"
import { getCoreWasm } from "../platform/CoreWasm.ts"
import { createFileRoute } from "@tanstack/react-router"
import { AsyncResult } from "effect/reactivity"
import { useEffect, useMemo, useState } from "react"
import { statsCatalogueAtom } from "../app/data.ts"
import { useAppStateValue, useLibraryReady } from "../app/hooks.ts"
import { EmptyState, LoadingRows } from "../components/lists/ListRow.tsx"
import { PageHeader } from "../components/shell/PageHeader.tsx"
import { statsAboutOpen, statsTableOpen } from "../lib/remembered.ts"

export const Route = createFileRoute("/listening-stats")({ component: ListeningStats })

const duration = (seconds: number) => {
  if (seconds > 0 && seconds < 60) return "Less than 1 min"
  const minutes = Math.floor(seconds / 60)
  return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} hr ${minutes % 60} min`
}
const minutes = (seconds: number) =>
  seconds > 0 && seconds < 6 ? "<0.1" : (seconds / 60).toFixed(1)

const dayLabelFormat = new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric" })
const dayLabelCache = new Map<string, string>()
const dateLabel = (day: string) => {
  if (!day) return ""
  const cached = dayLabelCache.get(day)
  if (cached !== undefined) return cached
  const formatted = dayLabelFormat.format(new Date(`${day}T12:00:00`))
  if (dayLabelCache.size >= 256) dayLabelCache.clear()
  dayLabelCache.set(day, formatted)
  return formatted
}

const localDayKey = (date: Date) => `${date.getFullYear()}-${date.getMonth() + 1}-${date.getDate()}`

function ListeningStats() {
  const hasState = useAppStateValue((s) => s !== null)
  const facts = useAppStateValue((s) => s?.episodeStates)
  const listeningLog = useAppStateValue((s) => s?.listeningLog)
  const ready = useLibraryReady()
  const catalogue = useAtomValue(statsCatalogueAtom)
  const [tableOpen, setTableOpen] = useState(() => statsTableOpen.get() ?? false)
  const [aboutOpen, setAboutOpen] = useState(() => statsAboutOpen.get() ?? false)
  const [dayRollover, setDayRollover] = useState(() => {
    const now = new Date()
    return { key: localDayKey(now), at: now.getTime() }
  })
  // Refresh calendar periods across midnight without recomputing stats every 30 s.
  useEffect(() => {
    const timer = setInterval(() => {
      const now = new Date()
      const key = localDayKey(now)
      setDayRollover((prev) => (prev.key === key ? prev : { key, at: now.getTime() }))
    }, 30_000)
    return () => clearInterval(timer)
  }, [])
  const episodes = AsyncResult.isSuccess(catalogue) ? catalogue.value.episodes : undefined
  const played = useMemo(
    () =>
      episodes === undefined
        ? []
        : Listening.playedForStoredEpisodes(Object.values(facts ?? {}), episodes),
    [facts, episodes]
  )
  const stats = useMemo(() => {
    const now = new Date(Math.max(dayRollover.at, Date.now()))
    const core = getCoreWasm()
    if (core) {
      const pad = (n: number) => String(n).padStart(2, "0")
      const localNow = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}T${pad(now.getHours())}:${pad(now.getMinutes())}:${pad(now.getSeconds())}`
      const mondayOffset = (now.getDay() + 6) % 7
      const weekStart = new Date(
        now.getFullYear(),
        now.getMonth(),
        now.getDate() - mondayOffset,
        0,
        0,
        0,
        0
      )
      const monthStart = new Date(now.getFullYear(), now.getMonth(), 1, 0, 0, 0, 0)
      return core.listeningStatsWithBounds({
        log: listeningLog ?? {},
        played,
        localNow,
        nowMs: now.getTime(),
        weekStartMs: weekStart.getTime(),
        monthStartMs: monthStart.getTime()
      })
    }
    return Listening.stats(listeningLog ?? {}, played, now)
  }, [listeningLog, played, dayRollover.at])
  const { empty, maximum, sameTotals } = useMemo(() => {
    const isEmpty = stats.totals.every((p) => p.seconds === 0 && p.finished === 0)
    const maxSeconds = Math.max(60, ...stats.days.map((d) => d.seconds))
    const firstDuration = duration(stats.totals[0]?.seconds ?? 0)
    const firstFinished = stats.totals[0]?.finished
    const allSame = stats.totals.every(
      (p) => duration(p.seconds) === firstDuration && p.finished === firstFinished
    )
    return { empty: isEmpty, maximum: maxSeconds, sameTotals: allSame }
  }, [stats])
  if (
    !hasState ||
    !ready ||
    !AsyncResult.isSuccess(catalogue) ||
    AsyncResult.isWaiting(catalogue)
  ) {
    return (
      <>
        <PageHeader
          title="Listening stats"
          backOnDesktop
          back={{ to: "/settings", label: "Settings", search: { group: "help" } }}
        />
        <LoadingRows label="Loading listening stats" />
      </>
    )
  }
  return (
    <>
      <PageHeader
        title="Listening stats"
        backOnDesktop
        back={{ to: "/settings", label: "Settings", search: { group: "help" } }}
      />
      <div className={`max-w-5xl space-y-8 pb-10 ${empty ? "" : "px-5 md:px-8"}`}>
        {/* Empty stats give a next step instead of a meaningless chart (COPY-03). */}
        {empty ? (
          <EmptyState title="No listening yet">
            Play an Episode and it’s counted here. Listening is counted from now on.
          </EmptyState>
        ) : (
          <>
            <section aria-labelledby="stats-periods">
              <h2
                id="stats-periods"
                className="mb-3 text-xs font-semibold tracking-[0.08em] text-muted-foreground uppercase"
              >
                Time listened and Episodes finished
              </h2>
              <div className={`grid gap-3 ${sameTotals ? "" : "sm:grid-cols-3"}`}>
                {stats.totals.flatMap((period, i) =>
                  sameTotals && i !== 2 ? (
                    []
                  ) : (
                    <section
                      key={["This week", "This month", "All time"][i]}
                      aria-label={["This week", "This month", "All time"][i]}
                      className="min-w-0 rounded-xl border p-4"
                    >
                      <h3 className="text-row font-medium">
                        {sameTotals
                          ? "This week, this month and all time"
                          : ["This week", "This month", "All time"][i]}
                      </h3>
                      <dl className="mt-3 space-y-3">
                        <div>
                          <dt className="text-small text-muted-foreground">Time listened</dt>
                          <dd className="text-title font-semibold tabular-nums">
                            {duration(period.seconds)}
                          </dd>
                        </div>
                        <div>
                          <dt className="text-small text-muted-foreground">Episodes finished</dt>
                          <dd className="text-title font-semibold tabular-nums">
                            {period.finished}
                          </dd>
                        </div>
                      </dl>
                    </section>
                  )
                )}
              </div>
            </section>
            <section aria-labelledby="stats-days">
              <h2
                id="stats-days"
                className="text-xs font-semibold tracking-[0.08em] text-muted-foreground uppercase"
              >
                Minutes listened by day
              </h2>
              <p className="mt-1 text-small">
                Last 30 days · Current streak:{" "}
                <strong>
                  {stats.streak} {stats.streak === 1 ? "day" : "days"}
                </strong>
              </p>
              <p className="mt-1 text-small text-muted-foreground">
                Consecutive days with listening, ending today or yesterday.
              </p>
              <p className="mt-4 text-small text-muted-foreground">
                Minutes listened · scale: 0–{minutes(maximum)} min
              </p>
              {/* Static bars have a complete table alternative and a visible border in forced colours. */}
              <div aria-hidden="true" className="mt-4 flex h-32 items-end gap-0.5 border-b">
                {stats.days.map((d) => (
                  <div
                    key={d.day}
                    className="min-w-0 flex-1 bg-primary forced-colors:border forced-colors:border-current forced-colors:bg-[Highlight]"
                    style={{
                      height: `${(d.seconds / maximum) * 100}%`,
                      minHeight: d.seconds > 0 ? 2 : 0,
                      // Zero days must stay empty in forced colours too (AX-02).
                      borderWidth: d.seconds > 0 ? undefined : 0
                    }}
                  />
                ))}
              </div>
              <div
                aria-hidden="true"
                className="mt-1 flex justify-between gap-2 text-small text-muted-foreground"
              >
                <span>{dateLabel(stats.days[0]?.day ?? "")}</span>
                <span>{dateLabel(stats.days.at(-1)?.day ?? "")}</span>
              </div>
              <details className="mt-3" open={tableOpen}>
                {/* Store before navigation can outrun the asynchronous toggle event (DATA-06). */}
                <summary
                  onClick={(event) => {
                    event.preventDefault()
                    statsTableOpen.set(!tableOpen)
                    setTableOpen(!tableOpen)
                  }}
                  className="cursor-pointer rounded px-1 py-2 font-medium"
                >
                  Daily listening table
                </summary>
                <table className="mt-2 w-full max-w-lg text-small">
                  <caption className="sr-only">
                    Minutes listened on each of the last 30 days
                  </caption>
                  <thead>
                    <tr className="border-b text-left">
                      <th scope="col" className="py-2">
                        Day
                      </th>
                      <th scope="col" className="py-2 text-right">
                        Minutes listened
                      </th>
                    </tr>
                  </thead>
                  <tbody>
                    {stats.days.map((d) => (
                      <tr key={d.day} className="border-b">
                        <th scope="row" className="py-2 text-left font-normal">
                          <time dateTime={d.day}>{dateLabel(d.day)}</time>
                        </th>
                        <td className="py-2 text-right tabular-nums">{minutes(d.seconds)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </details>
            </section>
            <section aria-labelledby="stats-podcasts">
              <h2
                id="stats-podcasts"
                className="mb-3 text-xs font-semibold tracking-[0.08em] text-muted-foreground uppercase"
              >
                Top podcasts by time listened
              </h2>
              <p className="mb-2 text-small text-muted-foreground">All time</p>
              {stats.podcasts.length === 0 ? (
                <p className="text-small text-muted-foreground">
                  Podcasts appear here when you listen.
                </p>
              ) : (
                <ol className="divide-y">
                  {stats.podcasts.slice(0, 10).map(([id, seconds]) => (
                    <li key={id} className="flex flex-wrap justify-between gap-x-4 gap-y-1 py-3">
                      <span className="min-w-0 basis-40 grow break-words font-medium">
                        {catalogue.value.podcasts.get(id) ?? "Removed Subscription"}
                      </span>
                      <span className="text-small tabular-nums">{duration(seconds)}</span>
                    </li>
                  ))}
                </ol>
              )}
            </section>
            <details className="text-small text-muted-foreground" open={aboutOpen}>
              <summary
                onClick={(event) => {
                  event.preventDefault()
                  statsAboutOpen.set(!aboutOpen)
                  setAboutOpen(!aboutOpen)
                }}
                className="cursor-pointer rounded px-1 py-2 font-medium"
              >
                About your stats
              </summary>
              <p className="mt-2 max-w-prose">
                Listening is counted from now on, across your Devices, even after you remove an
                Episode or Playlist. Weeks start on Monday; days follow the Device you listened on.
              </p>
              <p className="mt-2 max-w-prose">
                Episodes finished counts Episodes in your Library that you finished by listening.
                Marking an Episode Played by hand doesn’t count. Rewind or marking it Unplayed takes
                it out of this count; your time listened stays.
              </p>
            </details>
          </>
        )}
      </div>
    </>
  )
}
