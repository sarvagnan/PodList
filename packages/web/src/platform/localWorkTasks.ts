import { Library as LibraryApi } from "@podlist/api"
import { type Library, Mentions, Sql, State } from "@podlist/domain"
import { Schema } from "effect"
import { type ImportPodcast, readOpml } from "../library/OpmlImport.ts"
import { getCoreWasm } from "./CoreWasm.ts"
import { episodeRow, subscriptionRow } from "../sync/Catalogue.ts"

const StateJson = Schema.fromJsonString(State.State)
const CatalogueJson = Schema.fromJsonString(LibraryApi.CatalogueChanges)

type Tasks = {
  readonly catalogue: { readonly json: string }
  readonly episodeRows: { readonly episodes: ReadonlyArray<Library.Episode> }
  readonly fold: { readonly text: ReadonlyArray<string> }
  readonly encodeState: { readonly state: State.State }
  readonly decodeState: { readonly json: string }
  readonly decodeRows: { readonly rows: Sql.StoredStateRows }
  readonly opml: { readonly xml: string }
}

export type Request = {
  [K in keyof Tasks]: { readonly task: K } & Tasks[K]
}[keyof Tasks]

export const execute = (request: Request) => {
  switch (request.task) {
    case "catalogue": {
      const page = Schema.decodeSync(CatalogueJson)(request.json)
      return {
        cursor: page.cursor,
        more: page.more,
        subscriptions: [...page.subscriptions, ...(page.referencedSubscriptions ?? [])].map(
          subscriptionRow
        ),
        episodes: page.episodes.map(episodeRow)
      }
    }
    case "episodeRows":
      return request.episodes.map(episodeRow)
    case "fold": {
      const core = getCoreWasm()
      return core ? request.text.map((t) => core.foldMentions(t)) : request.text.map(Mentions.fold)
    }
    case "encodeState":
      // State is already validated in-memory and all fields have identity JSON encoding.
      return JSON.stringify(request.state)
    case "decodeState":
      return Schema.decodeSync(StateJson)(request.json)
    case "decodeRows":
      return Sql.rowsToState(request.rows)
    case "opml":
      return readOpml(request.xml)
  }
}

export type Reply = {
  readonly catalogue: {
    readonly cursor: number
    readonly more: boolean
    readonly subscriptions: ReadonlyArray<ReturnType<typeof subscriptionRow>>
    readonly episodes: ReadonlyArray<ReturnType<typeof episodeRow>>
  }
  readonly episodeRows: ReadonlyArray<ReturnType<typeof episodeRow>>
  readonly fold: ReadonlyArray<string>
  readonly encodeState: string
  readonly decodeState: State.State
  readonly decodeRows: State.State
  readonly opml: ReadonlyArray<ImportPodcast>
}

export type WorkReply =
  | { readonly id: number; readonly result: Reply[keyof Reply] }
  | { readonly id: number; readonly error: string }
