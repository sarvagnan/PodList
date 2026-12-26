import { Schema } from "effect"
import { DeviceId, EpisodeId, PlaylistId } from "./Ids.ts"
import { Seconds } from "./Units.ts"

/**
 * One Device plays at a time: the Playing Device (protocol v13, docs/design/playing-across-devices.md).
 * These are the messages of `POST /api/playing` and the live connection. The rules are in the
 * Rust library: `packages/core/src/domain/playing`.
 *
 * No clock of a Device is compared with another. What the server says has an age in milliseconds.
 * What a Device says has a time of the server's clock, which every status shows: the Device adds
 * what passed on its own clock since. The way of that status isn't counted, so such a time is
 * never later than it really was, however long a request waits on its way.
 */

/** A press that is older than this does nothing any more, here or on another Device. */
export const commandLifeMillis = 5_000
/** A playing Device that hasn't been heard from for this long is lost. */
export const lostAfterMillis = 30_000
/** How long a takeover waits for the other Device's exact place. */
export const yieldWaitMillis = 3_000

const Id = (type: typeof Schema.NonEmptyString) => type.pipe(Schema.check(Schema.isMaxLength(256)))
const Speed = Schema.Finite.pipe(
  Schema.check(Schema.isGreaterThanOrEqualTo(0.1), Schema.isLessThanOrEqualTo(10))
)
const Millis = Schema.Int.pipe(Schema.check(Schema.isGreaterThanOrEqualTo(0)))
/** Milliseconds on the server's clock. */
const Clock = Schema.Int
/** Rises each time playback moves to another Device, also across restarts of the server. */
const Takeover = Millis
/** Rises with each press of Play that the server hears of, on any Device. */
const Press = Millis
/** Made up by a client: one running app or tab, or one command. */
const Made = Schema.NonEmptyString.pipe(Schema.check(Schema.isMaxLength(64)))

export const Sleep = Schema.Union([
  Schema.TaggedStruct("After", { remainingSeconds: Seconds }),
  Schema.TaggedStruct("ChapterEnd", {}),
  Schema.TaggedStruct("EpisodeEnd", {})
])
export type Sleep = typeof Sleep.Type

/** What a Device has loaded: everything another one needs to go on from there. */
export const Item = Schema.Struct({
  episodeId: EpisodeId.pipe(Schema.check(Schema.isMaxLength(256))),
  /** The Playlist it plays from. Null for an Episode outside any Playlist. */
  playlistId: Schema.NullOr(PlaylistId.pipe(Schema.check(Schema.isMaxLength(256)))),
  position: Seconds,
  duration: Schema.NullOr(Seconds),
  /** The speed it plays at, wherever that was chosen. */
  speed: Speed,
  sleep: Schema.NullOr(Sleep)
})
export type Item = typeof Item.Type

export const Button = Schema.Union([
  Schema.TaggedStruct("Play", {}),
  Schema.TaggedStruct("Pause", {}),
  Schema.TaggedStruct("Seek", { position: Seconds }),
  /** Forwards, or backwards when negative. */
  Schema.TaggedStruct("Skip", { seconds: Schema.Finite }),
  Schema.TaggedStruct("Next", {}),
  Schema.TaggedStruct("Previous", {}),
  Schema.TaggedStruct("SetSpeed", { speed: Speed }),
  Schema.TaggedStruct("SetSleep", { sleep: Schema.NullOr(Sleep) }),
  /** Play this one instead of what is loaded. */
  Schema.TaggedStruct("PlayEntry", { item: Item })
])
export type Button = typeof Button.Type

/** Why sound can't start on the Playing Device: its browser wants a click first, or it has no audio. */
export const Problem = Schema.Literals(["needsClick", "cannotPlay"])

const sender = {
  deviceId: DeviceId.pipe(Schema.check(Schema.isMaxLength(128))),
  /** One running app or browser tab, made up at each start. Several can share a Device. */
  instance: Made
}

export const Request = Schema.Union([
  /** What is happening on this Device. It never pauses another that started later. */
  Schema.TaggedStruct("Announce", {
    ...sender,
    /** The takeover this Device last held, if any. */
    takeover: Schema.NullOr(Takeover),
    /** Null when there is nothing to say about playback here. */
    item: Schema.NullOr(Item),
    playing: Schema.Boolean,
    /** When Play was last pressed here. Null for never. */
    pressedAt: Schema.NullOr(Clock),
    /**
     * That was after `takeover`, and the server may not have heard of it. Otherwise it knows the
     * order itself, better than by a time that a Device estimates.
     */
    pressedSince: Schema.Boolean,
    problem: Schema.NullOr(Problem),
    /** The latest commands that were carried out. */
    handled: Schema.Array(Made).pipe(Schema.check(Schema.isMaxLength(8)))
  }),
  /** Become the Playing Device. Answers when the other one has stopped, or after 3 seconds. */
  Schema.TaggedStruct("Take", {
    ...sender,
    item: Item,
    /** False to only stop the other Device, before a Rewind. */
    playing: Schema.Boolean,
    /** Go on from the other Device's place, instead of from `item`. */
    continues: Schema.Boolean,
    /**
     * The `press` of the Playing Device that the person saw and moved from, so they pressed after
     * it, whatever the times say.
     */
    from: Schema.NullOr(Press),
    /** When Play was pressed. A later press elsewhere wins. */
    pressedAt: Clock,
    /**
     * When this Device was ready and asked. It may be long after the press, when the audio took
     * its time. Refused when that is over 5 seconds ago.
     */
    askedAt: Clock
  }),
  /** This Device has stopped, here. */
  Schema.TaggedStruct("Yield", { ...sender, takeover: Takeover, item: Item }),
  /** Work the buttons of the Playing Device. */
  Schema.TaggedStruct("Command", {
    ...sender,
    takeover: Takeover,
    /** What the person saw there. */
    episodeId: Id(Schema.NonEmptyString),
    /** A repeat with the same id counts once. */
    id: Made,
    /** Refused when that is over 5 seconds ago. */
    pressedAt: Clock,
    button: Button
  }),
  /** Fetch the commands for this Device. Each is given out once. */
  Schema.TaggedStruct("Claim", sender)
])
export type Request = typeof Request.Type

const kind = Schema.Literals(["pwa", "desktop", "android", "web"])

/** Who plays, for one Device: `here` and `offer` depend on who asks. */
export const Status = Schema.Struct({
  /** Rises with every change, also across restarts of the server. */
  revision: Schema.Int,
  /** The server's clock when it said this. Never goes back. */
  clock: Clock,
  device: Schema.NullOr(
    Schema.Struct({
      id: Schema.String,
      name: Schema.String,
      kind,
      /** The Device and instance that asks. */
      here: Schema.Boolean,
      takeover: Takeover,
      /**
       * Which press of Play it goes by, there or on another Device. Stays when the next Episode
       * starts by itself.
       */
      press: Press,
      /** Lost: it was playing, then stopped answering. */
      state: Schema.Literals(["playing", "paused", "lost"]),
      /** It is connected, so it can be controlled. */
      reachable: Schema.Boolean,
      item: Item,
      /** The age of `item`. While playing, its Position has gone on since. */
      itemAgoMillis: Millis,
      heardAgoMillis: Millis,
      problem: Schema.NullOr(Problem),
      handled: Schema.Array(Schema.String)
    })
  ),
  /** Another Device was further along in the Episode that goes on here. */
  offer: Schema.NullOr(
    Schema.Struct({
      id: Schema.Int,
      name: Schema.String,
      /** It is a place in this Entry. */
      episodeId: Schema.String,
      playlistId: Schema.NullOr(Schema.String),
      position: Seconds
    })
  ),
  /** A Device that is too old to take part played lately. */
  recent: Schema.NullOr(
    Schema.Struct({
      id: Schema.String,
      name: Schema.String,
      kind,
      episodeId: Schema.String,
      playlistId: Schema.String,
      position: Seconds,
      agoMillis: Millis
    })
  ),
  /** Commands wait for this Device. It fetches them with `Claim`. */
  commands: Schema.Int
})
export type Status = typeof Status.Type

export const Answer = Schema.Union([
  Schema.TaggedStruct("Announced", { status: Status }),
  Schema.TaggedStruct("Taken", {
    takeover: Takeover,
    item: Item,
    /** The other Device said this is its place. Otherwise it is the last that was known. */
    exact: Schema.Boolean,
    status: Status
  }),
  /** Another Device took over while this one waited. */
  Schema.TaggedStruct("Superseded", { takeover: Takeover, status: Status }),
  Schema.TaggedStruct("Yielded", { status: Status }),
  Schema.TaggedStruct("Accepted", { status: Status }),
  Schema.TaggedStruct("Refused", {
    /**
     * Nobody plays; playback has moved since; another Episode is loaded there now; it isn't
     * connected; too many commands are waiting; or it was asked over 5 seconds ago.
     */
    reason: Schema.Literals(["nobody", "moved", "episode", "unreachable", "busy", "late"]),
    status: Status
  }),
  Schema.TaggedStruct("Commands", {
    commands: Schema.Array(
      Schema.Struct({
        id: Schema.String,
        episodeId: Schema.String,
        button: Button,
        /** Since the press. */
        agoMillis: Millis
      })
    ),
    status: Status
  })
])
export type Answer = typeof Answer.Type
