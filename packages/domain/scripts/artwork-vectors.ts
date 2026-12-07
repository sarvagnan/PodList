import { Schema } from "effect"
import { ArtworkRules, Library, Protocol, Units } from "../src/index.ts"

export function buildArtworkVectors() {
  const chapters = Schema.decodeUnknownSync(Schema.Array(Library.Chapter))([
    { start: 10, title: "Opening", artwork: { url: "chapter-a.jpg" }, url: null },
    { start: 20, title: "No image", artwork: null, url: null },
    { start: 30, title: "Closing", artwork: { url: "chapter-c.jpg" }, url: null }
  ])
  const image = (url: string | null) => (url === null ? null : new Library.Artwork({ url }))
  const check = (
    name: string,
    position: number | null,
    episode: string | null,
    podcast: string | null
  ) => {
    const input = { artwork: image(episode), chapters }
    const result = ArtworkRules.resolve(
      { artwork: image(podcast) },
      input,
      position === null ? undefined : Units.Seconds.make(position)
    )
    return {
      name,
      position,
      episode,
      podcast,
      expected: result.artwork?.url ?? null,
      level: result.level
    }
  }
  return {
    protocolVersion: Protocol.version,
    chapters,
    cases: [
      check("Before first Chapter", 9.9, "episode.jpg", "podcast.jpg"),
      check("First Chapter begins", 10, "episode.jpg", "podcast.jpg"),
      check("Until next Chapter", 19.99, "episode.jpg", "podcast.jpg"),
      check("Chapter without image falls back to Episode", 20, "episode.jpg", "podcast.jpg"),
      check("Chapter without image falls back to podcast", 20, null, "podcast.jpg"),
      check("No artwork", 20, null, null),
      check("At final Chapter", 30, null, null),
      check("Past final Chapter", 150, null, null),
      check("No playback position", null, "episode.jpg", "podcast.jpg"),
      check("Podcast only", null, null, "podcast.jpg"),
      check("Empty catalogue art", null, null, null)
    ]
  }
}
