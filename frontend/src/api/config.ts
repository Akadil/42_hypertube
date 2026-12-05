/** Base URL for API calls. Same-origin (`/api`) by default: proxied by Vite in dev and nginx in prod. */
export const API_BASE_URL = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? '/api'

/**
 * Double-submit CSRF protection (see the Authentication section of openapi.yaml).
 * The server sets a readable `csrf_token` cookie next to the HttpOnly session cookie;
 * unsafe requests must echo its value in this header.
 */
export const CSRF_COOKIE = 'csrf_token'
export const CSRF_HEADER = 'X-CSRF-Token'
