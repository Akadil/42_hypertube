/**
 * Reads a cookie visible to JavaScript. HttpOnly cookies (like the session) are
 * intentionally invisible here.
 */
export function readCookie(name: string): string | null {
  for (const part of document.cookie.split('; ')) {
    const eq = part.indexOf('=')
    if (eq > 0 && part.slice(0, eq) === name) {
      try {
        return decodeURIComponent(part.slice(eq + 1))
      } catch {
        return null // malformed encoding
      }
    }
  }
  return null
}
