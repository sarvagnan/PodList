interface CachedEtag {
  readonly size: bigint
  readonly mtimeNs: bigint
  readonly etag: string
}

export const fileEtags = (limit: number) => {
  const cache = new Map<string, CachedEtag>()
  return {
    get(path: string, info: Pick<CachedEtag, "size" | "mtimeNs">) {
      const hit = cache.get(path)
      return hit && hit.size === info.size && hit.mtimeNs === info.mtimeNs ? hit.etag : undefined
    },
    set(path: string, entry: CachedEtag) {
      if (cache.size >= limit && !cache.has(path)) {
        const oldest = cache.keys().next().value
        if (oldest !== undefined) cache.delete(oldest)
      }
      cache.set(path, entry)
    }
  }
}

/** An explicit media type or encoding with a positive quality. Wildcards do not opt in. */
export const acceptsToken = (header: string | undefined, wanted: string): boolean => {
  if (!header) return false
  for (const part of header.split(",")) {
    const segments = part.split(";")
    const token = segments[0]?.trim().toLowerCase()
    if (token !== wanted) continue
    let quality = 1
    for (let i = 1; i < segments.length; i++) {
      const param = segments[i]?.trim()
      if (!param) continue
      const eq = param.indexOf("=")
      if (eq === -1) continue
      if (param.slice(0, eq).trim().toLowerCase() === "q") {
        const parsed = Number(param.slice(eq + 1).trim())
        if (Number.isFinite(parsed)) quality = parsed
      }
    }
    return quality > 0
  }
  return false
}
