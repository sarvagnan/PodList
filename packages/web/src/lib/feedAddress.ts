/** A feed address is staged exactly as entered, so the Library can match its identity. */
export function feedAddress(input: string): string | null {
  const value = input.trim()
  if (!/^https?:\/\//i.test(value) || /\s/.test(value)) return null
  try {
    const url = new URL(value)
    return url.hostname && !url.username && !url.password ? value : null
  } catch {
    return null
  }
}
