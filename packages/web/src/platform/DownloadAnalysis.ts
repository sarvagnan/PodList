import { audioModule } from "./Effects.ts"

type Source = { directory: FileSystemDirectoryHandle; file: File }
const gainVersion = 2
const urls = new Map<string, Source>()
const pending = new Map<
  string,
  { file: File; done: Promise<Float32Array | null>; cancel?: () => void }
>()
let queue = Promise.resolve()

const same = (a: File, b: File) => a.size === b.size && a.lastModified === b.lastModified
const current = async ({ file, directory }: Source) =>
  same(file, await (await directory.getFileHandle(file.name)).getFile())

async function cached({ file, directory }: Source) {
  const saved = await (await directory.getFileHandle(file.name + ".gain")).getFile()
  if (saved.size <= 56 || saved.size > 3456056 || saved.size % 4 !== 0) return null
  const bytes = await saved.arrayBuffer()
  const [version, size, modified] = new Float64Array(bytes, 0, 3)
  if (version !== gainVersion || size !== file.size || modified !== file.lastModified) return null
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes.slice(32)))
  const expected = new Uint8Array(bytes, 0, 32)
  if (!digest.every((v, i) => expected[i] === v)) return null
  const gains = new Float32Array(bytes, 56)
  return gains.every((v) => v >= 0 && v <= 4) ? gains : null
}

async function build(source: Source, job: { file: File; cancel?: () => void }) {
  const { file, directory } = source
  const active = () => pending.get(file.name) === job
  if (!active() || !(await current(source))) return null
  const module = await audioModule()
  if (!active()) return null
  const worker = new Worker(new URL("./analysis.worker.ts", import.meta.url), { type: "module" })
  let timer: ReturnType<typeof setTimeout> | undefined
  try {
    const gains = await new Promise<Float32Array<ArrayBuffer> | null>((resolve) => {
      job.cancel = () => resolve(null)
      timer = setTimeout(job.cancel, 10 * 60_000)
      worker.onerror = job.cancel
      worker.onmessage = ({ data }) => resolve(data)
      worker.postMessage({ file, module }, [])
    })
    if (!gains || !active() || !(await current(source))) return null
    const bytes = new Uint8Array(56 + gains.byteLength)
    new Float64Array(bytes.buffer, 32, 3).set([gainVersion, file.size, file.lastModified])
    bytes.set(new Uint8Array(gains.buffer), 56)
    bytes.set(new Uint8Array(await crypto.subtle.digest("SHA-256", bytes.subarray(32))))
    const handle = await directory.getFileHandle(file.name + ".gain", { create: true })
    const writer = await handle.createWritable()
    try {
      await writer.write(bytes)
      if (!active() || !(await current(source))) {
        await writer.abort()
        return null
      }
      await writer.close()
    } catch (error) {
      await writer.abort().catch(() => undefined)
      throw error
    }
    return gains
  } finally {
    clearTimeout(timer)
    worker.terminate()
  }
}

export function scheduleAnalysis(directory: FileSystemDirectoryHandle, file: File) {
  const source = { directory, file }
  const existing = pending.get(file.name)
  if (existing && same(existing.file, file)) return existing.done
  // An old listing may still be draining while a replacement is actively
  // being analyzed. Only mutation of the store can supersede that job.
  if (existing) return Promise.resolve(null)
  const job = { file, done: Promise.resolve<Float32Array | null>(null) }
  pending.set(file.name, job)
  job.done = cached(source)
    .catch(() => null)
    .then(async (result) => {
      if (pending.get(file.name) !== job) return null
      if (result) return result
      const next = queue.then(() => build(source, job))
      queue = next.then(
        () => undefined,
        () => undefined
      )
      return next
    })
    .catch(() => null)
    .finally(() => {
      if (pending.get(file.name) === job) pending.delete(file.name)
    })
  return job.done
}

export function bindDownload(url: string, directory: FileSystemDirectoryHandle, file: File) {
  urls.set(url, { directory, file })
}

export function unbindDownload(name: string, url?: string) {
  if (url) urls.delete(url)
  pending.get(name)?.cancel?.()
  pending.delete(name)
}

export function downloadGain(url: string) {
  const source = urls.get(url)
  return source && scheduleAnalysis(source.directory, source.file)
}
