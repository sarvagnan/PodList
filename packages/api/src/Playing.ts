import { Playing } from "@podlist/domain"
import { Schema } from "effect"
import { HttpApiEndpoint, HttpApiGroup } from "effect/http-api"

/** Playing request bodies are small. */
export const playingBodyBytes = 4096

/** This server can't say which Device plays. Clients hide the whole feature. */
export class PlayingNotAvailable extends Schema.TaggedError<PlayingNotAvailable>()(
  "PlayingNotAvailable",
  {},
  { httpApiStatus: 501 }
) {}

/** One Device plays at a time (protocol v13, docs/protocol/README.md). */
export class PlayingApi extends HttpApiGroup.make("playing").add(
  HttpApiEndpoint.post("playing", "/playing", {
    payload: Playing.Request,
    success: Playing.Answer,
    error: PlayingNotAvailable
  })
) {}

/** On the live connection of a client that asked with `protocol=13`. */
export const PlayingMessage = Schema.TaggedStruct("Playing", Playing.Status.fields)
