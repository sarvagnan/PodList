import { HttpApi } from "effect/http-api"
import { DirectoryApi } from "./Directory.ts"
import { LibraryApi } from "./Library.ts"
import { PlayingApi } from "./Playing.ts"
import { ReadsApi } from "./Reads.ts"
import { SubscriptionsApi } from "./Subscriptions.ts"
import { SyncApi } from "./Sync.ts"
import { SystemApi } from "./System.ts"

export * as Directory from "./Directory.ts"
export * as Library from "./Library.ts"
export * as Media from "./Media.ts"
export * as Playing from "./Playing.ts"
export * as Reads from "./Reads.ts"
export * as Subscriptions from "./Subscriptions.ts"
export * as Sync from "./Sync.ts"
export * as System from "./System.ts"

/** Library API behind the device pairing boundary (ADR 0016). */
export class PodListApi extends HttpApi.make("podlist")
  .add(SystemApi)
  .add(SyncApi)
  .add(LibraryApi)
  .add(SubscriptionsApi)
  .add(DirectoryApi)
  .add(ReadsApi)
  .add(PlayingApi)
  .prefix("/api") {}
