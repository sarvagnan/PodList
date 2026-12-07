import { Mentions, Protocol } from "../src/index.ts"

export function buildMigrationVectors() {
  const subscription = {
    id: "fold-sub",
    feed_url: "https://feed.test/fold",
    title: "Straße Café",
    subscribed_at: 0
  }
  const episode = {
    id: "fold-ep",
    subscription_id: subscription.id,
    guid: "guid",
    title: "FİŁM",
    description: "Cafe\u0301 Æß",
    published: 1,
    audio_url: "https://audio.test/1"
  }
  const sub = {
    id: subscription.id,
    feedUrl: subscription.feed_url,
    title: subscription.title,
    subscribedAt: 0,
    unsubscribedAt: null,
    artwork: null,
    author: null,
    description: null,
    playedThreshold: null,
    playbackSettings: {}
  }
  const ep = {
    id: episode.id,
    subscriptionId: sub.id,
    guid: "guid",
    title: episode.title,
    description: episode.description,
    published: 1,
    audioUrl: episode.audio_url,
    artwork: null,
    duration: null,
    chapters: [],
    audioUpdatedAt: null
  }
  const subUrl = "https://publisher.test/podcast",
    epUrl = "https://publisher.test/episode"
  const page = (
    cursor: number,
    links: { websiteUrl?: string | null },
    epLinks: { websiteUrl?: string | null }
  ) => ({
    cursor,
    subscriptions: [{ ...sub, ...links }],
    episodes: [{ ...ep, ...epLinks }],
    more: false
  })
  return {
    protocolVersion: Protocol.version,
    mentions: {
      schemaVersion: 3,
      subscription,
      episode,
      expected: {
        subscription: { id: sub.id, title_folded: Mentions.fold(sub.title) },
        episode: {
          id: ep.id,
          title_folded: Mentions.fold(ep.title),
          description_folded: Mentions.fold(ep.description)
        }
      }
    },
    catalogueReplay: {
      initial: { subscriptions: [sub], episodes: [ep], catalogueCursor: 8 },
      steps: [
        {
          since: 0,
          page: page(8, { websiteUrl: subUrl }, { websiteUrl: epUrl }),
          expected: { podcast: subUrl, episode: epUrl }
        },
        { since: 8, page: page(9, {}, {}), expected: { podcast: subUrl, episode: epUrl } },
        {
          since: 9,
          page: page(10, { websiteUrl: null }, { websiteUrl: null }),
          expected: { podcast: null, episode: null }
        }
      ]
    }
  }
}
