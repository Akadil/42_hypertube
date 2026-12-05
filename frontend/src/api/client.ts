import type { components } from './schema'

export type Schemas = components['schemas']

const BASE_URL = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? '/api'
const TOKEN_KEY = 'hypertube.token'

export const tokenStore = {
  get(): string | null {
    try {
      return localStorage.getItem(TOKEN_KEY)
    } catch {
      return null
    }
  },
  set(token: string) {
    try {
      localStorage.setItem(TOKEN_KEY, token)
    } catch {
      /* storage unavailable */
    }
  },
  clear() {
    try {
      localStorage.removeItem(TOKEN_KEY)
    } catch {
      /* storage unavailable */
    }
  },
}

export class ApiError extends Error {
  readonly status: number
  readonly code?: string
  readonly fields: Record<string, string>

  constructor(status: number, body?: Partial<Schemas['ValidationError']>) {
    super(body?.message ?? `HTTP ${status}`)
    this.status = status
    this.code = body?.code
    this.fields = Object.fromEntries((body?.errors ?? []).map((e) => [e.field, e.message]))
  }
}

type Listener = () => void
let onUnauthorized: Listener | null = null
/** Registered by the auth provider: called when a request returns 401 with a token. */
export function setUnauthorizedHandler(fn: Listener | null) {
  onUnauthorized = fn
}

interface RequestOptions {
  method?: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE'
  body?: unknown
  query?: Record<string, string | number | boolean | undefined | null>
  signal?: AbortSignal
  /** Do not trigger the global 401 handler (e.g. for the login call itself). */
  skipAuthHandling?: boolean
}

export async function request<T>(path: string, opts: RequestOptions = {}): Promise<T> {
  const { method = 'GET', body, query, signal, skipAuthHandling } = opts

  const params = new URLSearchParams()
  for (const [k, v] of Object.entries(query ?? {})) {
    if (v !== undefined && v !== null && v !== '') params.set(k, String(v))
  }
  const qs = params.toString()
  const url = `${BASE_URL}${path}${qs ? `?${qs}` : ''}`

  const headers: Record<string, string> = { Accept: 'application/json' }
  const token = tokenStore.get()
  if (token) headers.Authorization = `Bearer ${token}`

  let payload: BodyInit | undefined
  if (body instanceof FormData) {
    payload = body
  } else if (body !== undefined) {
    headers['Content-Type'] = 'application/json'
    payload = JSON.stringify(body)
  }

  const res = await fetch(url, { method, headers, body: payload, signal })

  if (!res.ok) {
    let errBody: Partial<Schemas['ValidationError']> | undefined
    try {
      errBody = await res.json()
    } catch {
      /* non-JSON error */
    }
    if (res.status === 401 && token && !skipAuthHandling) onUnauthorized?.()
    throw new ApiError(res.status, errBody)
  }

  if (res.status === 204) return undefined as T
  return (await res.json()) as T
}
