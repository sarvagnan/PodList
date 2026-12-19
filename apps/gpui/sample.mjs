// A two-minute, quiet arpeggio for the 120-second Long listening episodes.
// Keep the shared demo's silent MP3s unchanged for cross-client benchmarks.
import { writeFileSync } from "node:fs"

export function makeSample(path) {
  const rate = 16000
  const bytes = rate * 120 * 2
  const audio = Buffer.alloc(44 + bytes)
  audio.write("RIFF")
  audio.writeUInt32LE(36 + bytes, 4)
  audio.write("WAVEfmt ", 8)
  audio.writeUInt32LE(16, 16)
  audio.writeUInt16LE(1, 20)
  audio.writeUInt16LE(1, 22)
  audio.writeUInt32LE(rate, 24)
  audio.writeUInt32LE(rate * 2, 28)
  audio.writeUInt16LE(2, 32)
  audio.writeUInt16LE(16, 34)
  audio.write("data", 36)
  audio.writeUInt32LE(bytes, 40)
  const notes = [
    261.63, 329.63, 392, 493.88, 440, 392, 329.63, 293.66, 220, 261.63, 329.63, 392, 349.23, 329.63,
    293.66, 196
  ]
  for (let i = 0; i < bytes / 2; i++) {
    const t = i / rate
    const phase = t % 0.5
    const hz = notes[Math.floor(t * 2) % notes.length]
    const envelope = Math.min(1, phase * 100, (0.5 - phase) * 100) * Math.exp(-6 * phase)
    audio.writeInt16LE(Math.round(3600 * envelope * Math.sin(2 * Math.PI * phase * hz)), 44 + i * 2)
  }
  writeFileSync(path, audio)
}
