import type { AudioSettings } from "@podlist/domain"
import processorUrl from "./effects-worklet.js?url&no-inline"
import wasmUrl from "./effects.wasm?url&no-inline"

export type Effects = ReturnType<typeof AudioSettings.resolve>
export const hasEffects = (value: Effects | undefined) =>
  !!value &&
  (value.trimSilence !== "off" ||
    value.normalizeVolume ||
    value.monoAudio ||
    value.enhanceSpeech !== "off")

export const supportsEffects = () =>
  typeof AudioWorkletNode !== "undefined" && typeof WebAssembly !== "undefined"

let compiled: Promise<WebAssembly.Module> | undefined
export function audioModule() {
  return (compiled ??= fetch(wasmUrl)
    .then(async (response) => WebAssembly.compile(await response.arrayBuffer()))
    .catch((error) => {
      compiled = undefined
      throw error
    }))
}

export async function effectsNode(context: BaseAudioContext, settings: Effects, detect = false) {
  const [module] = await Promise.all([audioModule(), context.audioWorklet.addModule(processorUrl)])
  return new AudioWorkletNode(context, "podlist-effects", {
    outputChannelCount: [2],
    processorOptions: { module, settings, detect }
  })
}
