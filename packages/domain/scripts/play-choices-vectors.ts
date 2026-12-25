import { PlayChoices } from "../src/index.ts"

type Choices = PlayChoices.PlayChoices

/** Carrying a Device's own Play choices over to the shared ones (protocol v13). */
export function buildPlayChoicesVectors() {
  const check = (
    name: string,
    shared: Choices | null,
    own: Choices,
    expected: {
      readonly carry: Choices | null
      readonly replaced: ReadonlyArray<PlayChoices.Replaced>
      readonly now: Required<Choices>
    }
  ) => ({ name, shared, own, expected })
  const { defaults } = PlayChoices
  return {
    defaults,
    cases: [
      check(
        "Nothing was changed here and nothing is shared",
        null,
        {},
        {
          carry: null,
          replaced: [],
          now: defaults
        }
      ),
      check(
        "A changed choice is carried over, and counts before it was",
        null,
        {
          playPlacement: "top"
        },
        {
          carry: { playPlacement: "top" },
          replaced: [],
          now: { ...defaults, playPlacement: "top" }
        }
      ),
      check(
        "The same choice was shared already",
        { playPlacement: "top" },
        {
          playPlacement: "top"
        },
        { carry: null, replaced: [], now: { ...defaults, playPlacement: "top" } }
      ),
      check(
        "Another Device was first",
        { playPlacement: "top" },
        {
          playPlacement: "beforeCurrent",
          resumeContext: true
        },
        {
          carry: { resumeContext: true },
          replaced: [{ setting: "playPlacement", from: "beforeCurrent", to: "top" }],
          now: { ...defaults, playPlacement: "top", resumeContext: true }
        }
      ),
      check(
        "A default that was chosen wins over a change made here",
        { playlistPlay: "keep" },
        {
          playlistPlay: "top"
        },
        {
          carry: null,
          replaced: [{ setting: "playlistPlay", from: "top", to: "keep" }],
          now: defaults
        }
      ),
      check(
        "A default nobody touched here is replaced without a word",
        { resumeContext: true },
        {},
        {
          carry: null,
          replaced: [],
          now: { ...defaults, resumeContext: true }
        }
      )
    ]
  }
}
