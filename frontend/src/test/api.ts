import { vi } from 'vitest'

export const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

export const noContent = () => new Response(null, { status: 204 })

type Route = () => Response | Promise<Response>

/**
 * Replaces `fetch` with a router keyed by "METHOD /path" (without the /api prefix).
 * A handler runs per request, so each call gets a fresh Response. Unmatched requests fail loudly.
 * Returns the fetch mock so tests can assert on the calls.
 */
export function mockApi(routes: Record<string, Route>) {
  const fetchMock = vi.fn(async (url: string, init?: RequestInit) => {
    const key = `${init?.method ?? 'GET'} ${url.replace('/api', '').split('?')[0]}`
    const route = routes[key]
    if (!route) throw new Error(`Unexpected request: ${key}`)
    return route()
  })
  vi.stubGlobal('fetch', fetchMock)
  return fetchMock
}

/** A request that never answers (to test loading states). */
export const pending: Route = () => new Promise<Response>(() => undefined)
