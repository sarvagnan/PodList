import { normalizeAppleDirectoryResults } from "../../feeds/src/DirectoryResults.ts"

// Recorded Apple Search API response, projected onto the fields used by PodList.
// Search: media=podcast&entity=podcast&limit=2&term=the%20memory%20palace
const recording = {
  resultCount: 2,
  results: [
    {
      collectionName: "the memory palace",
      artistName: "Nate DiMeo",
      feedUrl: "http://feeds.thememorypalace.us/thememorypalace",
      artworkUrl600:
        "https://is1-ssl.mzstatic.com/image/thumb/Podcasts126/v4/3a/f8/4a/3af84a2d-8b4e-3e52-2910-2d98f2beb5db/mza_11754819811678253838.png/600x600bb.jpg",
      artworkUrl100:
        "https://is1-ssl.mzstatic.com/image/thumb/Podcasts126/v4/3a/f8/4a/3af84a2d-8b4e-3e52-2910-2d98f2beb5db/mza_11754819811678253838.png/100x100bb.jpg"
    },
    {
      collectionName: "The Memory Palace Podcast",
      artistName: "The Memory Palace Podcast",
      feedUrl: "https://anchor.fm/s/d9e48fd4/podcast/rss",
      artworkUrl600:
        "https://is1-ssl.mzstatic.com/image/thumb/Podcasts116/v4/18/64/8b/18648b9d-32f1-513d-ab02-50ed4316d549/mza_3637228996761956957.jpg/600x600bb.jpg",
      artworkUrl100:
        "https://is1-ssl.mzstatic.com/image/thumb/Podcasts116/v4/18/64/8b/18648b9d-32f1-513d-ab02-50ed4316d549/mza_3637228996761956957.jpg/100x100bb.jpg"
    }
  ]
}

export function buildDirectoryVectors() {
  const cases = [
    { name: "Recorded Apple search for the memory palace", response: recording },
    { name: "No matches", response: { resultCount: 0, results: [] } },
    {
      name: "Optional fields, duplicate addresses and unusable feeds",
      response: {
        resultCount: 7,
        results: [
          { collectionName: "Missing feed" },
          {
            feedUrl: "https://example.test/one",
            collectionName: "First title",
            artistName: "Author",
            artworkUrl100: "small.jpg"
          },
          {
            feedUrl: "https://example.test/one",
            collectionName: "Second title",
            artworkUrl600: "large.jpg"
          },
          {
            feedUrl: "https://example.test/two",
            collectionName: " ",
            artistName: " ",
            artworkUrl600: " ",
            artworkUrl100: "fallback.jpg"
          },
          { feedUrl: "file:///directory-entry", collectionName: "Local file" },
          { feedUrl: "https://guest:pass@example.test/rss", collectionName: "Credentials" },
          { feedUrl: "https://example.test/three" }
        ]
      }
    }
  ]
  return {
    cases: cases.map(({ name, response }) => ({
      name,
      response,
      standalone: normalizeAppleDirectoryResults(response.results),
      server: normalizeAppleDirectoryResults(response.results, "server")
    }))
  }
}
