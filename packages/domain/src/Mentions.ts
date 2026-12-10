import { foldData } from "./MentionsFoldData.ts"

// Unicode 17.0.0: NFD → full default (non-Turkic) case fold → NFD → remove accent marks →
// replace undecomposable accented letters (mentions-fold.py lists both). Vowel signs and
// kana voicing are not accents and stay. Per-scalar mappings avoid host Unicode differences.
const mappings = new Map<number, string>()
for (const chunk of foldData) {
  for (const row of chunk.split(";")) {
    const [source, target = ""] = row.split(":")
    mappings.set(
      Number.parseInt(source ?? "", 16),
      target === ""
        ? ""
        : String.fromCodePoint(...target.split(",").map((cp) => Number.parseInt(cp, 16)))
    )
  }
}

// ASCII code points (0x00–0x7f) have identical fold results to String.prototype.toLowerCase().
// oxlint-disable-next-line eslint/no-control-regex
const hasNonAscii = /[^\x00-\x7f]/

export const fold = (text: string): string => {
  if (!hasNonAscii.test(text)) return text.toLowerCase()
  const len = text.length
  let result = ""
  let asciiStart = -1
  let i = 0
  while (i < len) {
    const code = text.charCodeAt(i)
    if (code < 0x80) {
      if (asciiStart === -1) asciiStart = i
      i++
      continue
    }
    if (asciiStart !== -1) {
      result += text.slice(asciiStart, i).toLowerCase()
      asciiStart = -1
    }
    const cp = text.codePointAt(i) ?? 0
    const step = cp > 0xffff ? 2 : 1
    if (cp >= 0xac00 && cp <= 0xd7a3) {
      const syllable = cp - 0xac00
      result += String.fromCodePoint(
        0x1100 + Math.floor(syllable / 588),
        0x1161 + Math.floor((syllable % 588) / 28)
      )
      if (syllable % 28 !== 0) result += String.fromCodePoint(0x11a7 + (syllable % 28))
    } else {
      result += mappings.get(cp) ?? (step === 2 ? text.slice(i, i + 2) : text[i]!)
    }
    i += step
  }
  if (asciiStart !== -1) {
    result += text.slice(asciiStart).toLowerCase()
  }
  return result
}
