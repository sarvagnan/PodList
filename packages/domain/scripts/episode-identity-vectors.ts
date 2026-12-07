import { Schema } from "effect"
import { parseFeed } from "../../feeds/src/FeedParser.ts"
import { BringOver, EpisodeIdentity, Ids, Library, Operation } from "../src/index.ts"
import { initialState } from "./protocol.ts"

const rss = (items: string[][]) =>
  "<rss><channel><title>Identity</title>" +
  items
    .map(
      ([guid, title, audio]) =>
        `<item><guid>${guid}</guid><title>${title}</title><pubDate>Mon, 09 Nov 2026 00:00:00 GMT</pubDate><enclosure url="https://example.test/${audio}.mp3"/></item>`
    )
    .join("") +
  "</channel></rss>"

export function buildIdentityVectors() {
  const first = rss([
    ["stable", "Exact", "one"],
    ["old-audio", "Renamed", "two"],
    ["old-title", "Same title", "three"],
    ["left", "Left", "shared"],
    ["right", "Right", "shared"],
    ["old-claim", "Old claim", "collision"]
  ])
  const next = rss([
    ["stable", "Changed", "new"],
    ["new-audio", "Different", "two"],
    ["new-title", "Same title", "another"],
    ["ambiguous", "No title match", "shared"],
    ["separate", "Exact", "one"],
    ["first-claim", "First", "collision"],
    ["second-claim", "Second", "collision"]
  ])
  const previous = parseFeed(first).episodes
  const incoming = parseFeed(next).episodes
  const catalogue = new Map(previous.map((episode) => [episode.guid, episode]))
  const guids = new Set(incoming.map((episode) => episode.guid))
  const matches = incoming.map((episode) => {
    const match = EpisodeIdentity.matchEpisode(episode, catalogue.values(), guids)
    if (match) catalogue.delete(match.guid)
    catalogue.set(episode.guid, episode)
    return { guid: episode.guid, previous: match?.guid ?? null }
  })

  const sub = (id: string, feed: string) =>
    Schema.decodeUnknownSync(Library.Subscription)({
      id,
      feedUrl: `https://example.test/${feed}`,
      title: feed,
      subscribedAt: 0,
      author: null,
      description: null,
      artwork: null,
      unsubscribedAt: null,
      playedThreshold: null,
      playbackSettings: {}
    })
  const episode = (id: string, subscriptionId: string) =>
    Schema.decodeUnknownSync(Library.Episode)({
      id,
      subscriptionId,
      guid: "shared-guid",
      title: "Episode",
      description: "",
      published: 1,
      duration: null,
      audioUrl: "https://example.test/audio",
      artwork: null,
      chapters: [],
      audioUpdatedAt: null
    })
  const operations = [
    { _tag: "AddEntry", playlistId: "default", episodeId: "local-episode", placement: "last" },
    {
      _tag: "ReportPosition",
      playlistId: "default",
      episodeId: "local-episode",
      position: 17,
      listenedAt: 100,
      listening: [{ subscriptionId: "local-feed", day: "2026-11-09", seconds: 7 }]
    },
    { _tag: "SetStar", episodeId: "local-episode", starred: true }
  ].map((change, i) =>
    Schema.decodeUnknownSync(Operation.Operation)({
      id: `transfer-${i}`,
      deviceId: "phone",
      recordedAt: 100 + i,
      sequence: i + 1,
      change
    })
  )
  const source = {
    subscriptions: [sub("local-feed", "one")],
    episodes: [episode("local-episode", "local-feed")],
    operations,
    state: initialState(),
    downloads: []
  }
  const destination = {
    subscriptions: [sub("other", "two"), sub("remote-feed", "one")],
    episodes: [episode("wrong", "other"), episode("remote-episode", "remote-feed")]
  }
  const ids = BringOver.matchCatalogue(source, destination)
  const mapped = BringOver.mapBringOver(source, destination, {
    sourceDevice: Ids.DeviceId.make("phone"),
    destinationDevice: Ids.DeviceId.make("phone"),
    serverVersion: 7,
    playlists: new Map(),
    views: new Map()
  })
  return {
    poll: { first, next, matches },
    transfer: {
      source,
      destination,
      subscriptions: Object.fromEntries(ids.subscriptions),
      episodes: Object.fromEntries(ids.episodes),
      operations: mapped.operations
    }
  }
}
