/** Only allow in-app paths as post-login destinations (prevents open redirects). */
export function safeRedirect(path: unknown): string {
  return typeof path === 'string' && path.startsWith('/') && !path.startsWith('//') ? path : '/'
}
