import { Layer } from "effect"
import { FetchHttpClient, type HttpClient } from "effect/http"
import { Catalogue } from "./Catalogue.ts"
import { Chapters } from "./Chapters.ts"
import * as Database from "./Database.ts"
import { Directory } from "./Directory.ts"
import { Library } from "./Library.ts"
import { Poller } from "./Poller.ts"
import { Subscriptions } from "./Subscriptions.ts"
import { SyncStore } from "./SyncStore.ts"

export const serverServices = (
  databasePath: string,
  network: Layer.Layer<HttpClient.HttpClient> = FetchHttpClient.layer
) =>
  Layer.mergeAll(
    SyncStore.layer,
    Poller.layer,
    Subscriptions.layer,
    Catalogue.layer,
    Directory.layer,
    Chapters.layer
  ).pipe(
    Layer.provideMerge(Library.layer),
    Layer.provide(network),
    Layer.provideMerge(Database.layer(databasePath))
  )
