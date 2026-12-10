/** 1:02:03 or 4:05: a Position or duration in seconds as people read it. */
export const formatTime = (seconds: number) => {
  const s = Math.max(0, Math.round(seconds))
  const h = Math.floor(s / 3600)
  const m = Math.floor((s % 3600) / 60)
  const sec = s % 60
  const secStr = sec < 10 ? `0${sec}` : String(sec)
  if (h > 0) {
    const minStr = m < 10 ? `0${m}` : String(m)
    return `${h}:${minStr}:${secStr}`
  }
  return `${m}:${secStr}`
}

/** "45 min" or "1 hr 12 min": an Episode's length in a list. */
export const formatLength = (seconds: number) => {
  const minutes = Math.max(1, Math.round(seconds / 60))
  const h = Math.floor(minutes / 60)
  const m = minutes % 60
  if (h === 0) return `${m} min`
  return m === 0 ? `${h} hr` : `${h} hr ${m} min`
}

const dayMillis = 86_400_000

// Module-level formatters avoid reconstructing Intl.DateTimeFormat per virtual EpisodeRow,
// while invalidating cleanly when the host timezone changes.
let cachedTimeZone: string | undefined
let sameYearFormat: Intl.DateTimeFormat | null = null
let withYearFormat: Intl.DateTimeFormat | null = null
let cachedDayStart = Number.NaN
let cachedDayEnd = Number.NaN
let cachedYear = 0

const formattersForCurrentTimeZone = () => {
  const timeZone = Intl.DateTimeFormat().resolvedOptions().timeZone
  if (timeZone === cachedTimeZone && sameYearFormat !== null && withYearFormat !== null) {
    return { sameYear: sameYearFormat, withYear: withYearFormat }
  }
  cachedTimeZone = timeZone
  cachedDayStart = Number.NaN
  cachedDayEnd = Number.NaN
  cachedYear = 0
  const tzOption = timeZone ? { timeZone } : {}
  sameYearFormat = new Intl.DateTimeFormat("en-GB", {
    day: "numeric",
    month: "short",
    ...tzOption
  })
  withYearFormat = new Intl.DateTimeFormat("en-GB", {
    day: "numeric",
    month: "short",
    year: "numeric",
    ...tzOption
  })
  return { sameYear: sameYearFormat, withYear: withYearFormat }
}

const dayBoundsFor = (now: number) => {
  if (now >= cachedDayStart && now < cachedDayEnd) {
    return { startOfToday: cachedDayStart, currentYear: cachedYear }
  }
  const today = new Date(now)
  const year = today.getFullYear()
  const month = today.getMonth()
  const day = today.getDate()
  const startOfToday = new Date(year, month, day).getTime()
  const endOfToday = new Date(year, month, day + 1).getTime()
  cachedDayStart = startOfToday
  cachedDayEnd = endOfToday
  cachedYear = year
  return { startOfToday, currentYear: year }
}

/** "Today", "Yesterday", "3 Nov", or "3 Nov 2025" outside the current year. */
export const formatPublished = (published: number, now = Date.now()) => {
  const { sameYear, withYear } = formattersForCurrentTimeZone()
  const { startOfToday, currentYear } = dayBoundsFor(now)
  if (published >= startOfToday) return "Today"
  if (published >= startOfToday - dayMillis) return "Yesterday"
  const date = new Date(published)
  return date.getFullYear() === currentYear ? sameYear.format(date) : withYear.format(date)
}
