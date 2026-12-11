import { type Operation, type State, TimelineRules } from "@podlist/domain"

type ReportPosition = Extract<Operation.Change, { readonly _tag: "ReportPosition" }>

/** The shown State already includes the report. An earlier point within one minute
 * means this report did not add a Timeline point, so a newer report may replace it. */
export const hasEarlierTimelinePoint = (state: State.State, report: ReportPosition) => {
  const point = state.playlists
    .find(({ id }) => id === report.playlistId)
    ?.timeline.findLast(
      (point) =>
        point.episodeId === report.episodeId &&
        point.at <= report.listenedAt &&
        report.listenedAt - point.at < TimelineRules.spacingMillis
    )
  return point !== undefined && point.at < report.listenedAt
}
