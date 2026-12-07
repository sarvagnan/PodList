import { fromId3 } from "../../feeds/src/Id3Chapters.ts"

const uint32 = (n: number) => [n >>> 24, (n >>> 16) & 255, (n >>> 8) & 255, n & 255]
const syncsafe = (n: number) => [n >>> 21, (n >>> 14) & 127, (n >>> 7) & 127, n & 127]
function tag(version: number, tagFlags = 0, frameFlags = 0, titleFlags = 0) {
  const frame = (id: string, bytes: number[], flags: number) => [
    ...Buffer.from(id),
    ...(version === 3 ? uint32(bytes.length) : syncsafe(bytes.length)),
    0,
    flags,
    ...bytes
  ]
  const chapter = (ms: number, title: number[]) =>
    frame(
      "CHAP",
      [
        ...Buffer.from(`id-${ms}`),
        0,
        ...uint32(ms),
        ...uint32(ms + 500),
        ...Array<number>(8).fill(255),
        ...frame("TIT2", title, titleFlags)
      ],
      frameFlags
    )
  const frames = [
    ...chapter(12345, [3, ...Buffer.from("Café")]),
    ...chapter(0, [1, 254, 255, 0, 65, 0, 66]),
    ...chapter(2500, [0, ...Buffer.from("é".repeat(130), "latin1")]),
    ...chapter(1000, [1, 255, 254, 65, 0, 66, 0]),
    ...chapter(5000, [2, 0, 67, 0, 68])
  ]
  return Buffer.from([
    ...Buffer.from("ID3"),
    version,
    0,
    tagFlags,
    ...syncsafe(frames.length),
    ...frames
  ])
}
export function buildId3Vectors() {
  const cases: [string, Buffer][] = [
    ["ID3v2.3 sizes and encoded titles", tag(3)],
    ["ID3v2.4 syncsafe sizes and encoded titles", tag(4)],
    ["no ID3 tag", Buffer.from("audio")],
    ["truncated CHAP", tag(4).subarray(0, 28)],
    ["unsynchronized tag", tag(4, 128)],
    ["extended header", tag(3, 64)],
    ["transformed CHAP", tag(4, 0, 8)],
    ["transformed title", tag(4, 0, 0, 8)]
  ]
  return {
    cases: cases.map(([name, bytes]) => ({
      name,
      base64: bytes.toString("base64"),
      chapters: fromId3(bytes).map(({ start, title, url }) => ({
        start,
        title,
        artwork: null,
        url
      }))
    }))
  }
}
