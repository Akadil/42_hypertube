import { readCookie } from '../lib/cookies'
import { API_BASE_URL, CSRF_COOKIE, CSRF_HEADER } from './config'
import type { components } from './schema'

export type Schemas = components['schemas']

/*
 * Authentication model
 * --------------------
 * The browser is authenticated by an HttpOnly session cookie set by the backend.
 * This code never sees or stores a credential: the browser attaches the cookie itself,
 * so an XSS bug cannot exfiltrate the session. Unsafe methods carry a CSRF token
 * (double-submit cookie) so other sites cannot forge requests with that cookie.
 */

export class ApiError extends Error {
  readonly status: number
  readonly code?: string
  readonly fields: Record<string, string>

  constructor(status: number, body?: Partial<Schemas['ValidationError']>) {
    super(body?.message ?? `HTTP ${status}`)
    this.name = 'ApiError'
    this.status = status
    this.code = body?.code
    this.fields = Object.fromEntries((body?.errors ?? []).map((e) => [e.field, e.message]))
  }
}

let onUnauthorized: (() => void) | null = null
/** Registered by the auth provider: called when the session turns out to be missing or expired. */
export function setUnauthorizedHandler(fn: (() => void) | null) {
  onUnauthorized = fn
}

type Method = 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE'
const UNSAFE_METHODS: ReadonlySet<Method> = new Set(['POST', 'PUT', 'PATCH', 'DELETE'])

interface RequestOptions {
  method?: Method
  body?: unknown
  query?: Record<string, string | number | boolean | undefined | null>
  signal?: AbortSignal
  /**
   * Do not treat a 401 as "session expired". For auth endpoints and the initial
   * session probe, where 401 is an expected answer rather than a lost session.
   */
  skipAuthHandling?: boolean
}

export async function request<T>(path: string, opts: RequestOptions = {}): Promise<T> {
  const { method = 'GET', body, query, signal, skipAuthHandling } = opts

  const params = new URLSearchParams()
  for (const [k, v] of Object.entries(query ?? {})) {
    if (v !== undefined && v !== null && v !== '') params.set(k, String(v))
  }
  const qs = params.toString()
  const url = `${API_BASE_URL}${path}${qs ? `?${qs}` : ''}`

  const headers: Record<string, string> = { Accept: 'application/json' }
  if (UNSAFE_METHODS.has(method)) {
    const csrf = readCookie(CSRF_COOKIE)
    if (csrf) headers[CSRF_HEADER] = csrf
  }

  let payload: BodyInit | undefined
  if (body instanceof FormData) {
    payload = body // the browser sets the multipart boundary
  } else if (body !== undefined) {
    headers['Content-Type'] = 'application/json'
    payload = JSON.stringify(body)
  }

  const res = await fetch(url, {
    method,
    headers,
    body: payload,
    signal,
    credentials: 'same-origin', // send the session cookie; never to other origins
  })

  if (!res.ok) {
    let errBody: Partial<Schemas['ValidationError']> | undefined
    try {
      errBody = await res.json()
    } catch {
      /* non-JSON error body */
    }
    if (res.status === 401 && !skipAuthHandling) onUnauthorized?.()
    throw new ApiError(res.status, errBody)
  }

  if (res.status === 204) return undefined as T
  return (await res.json()) as T
}
