export const putRecent = <A>(cache: Map<string, A>, limit: number, key: string, entry: A) => {
  cache.delete(key)
  if (cache.size >= limit) {
    const oldest = cache.keys().next().value
    if (oldest !== undefined) cache.delete(oldest)
  }
  cache.set(key, entry)
}
