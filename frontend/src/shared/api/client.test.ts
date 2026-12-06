import { beforeEach, describe, expect, it, vi } from 'vitest'
import { ApiError, request, setUnauthorizedHandler } from './index'

const fetchMock = vi.fn()
const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } })

/** The `[url, init]` of the n-th fetch call. */
const call = (n = 0) => fetchMock.mock.calls[n] as [string, RequestInit & { headers: Record<string, string> }]

beforeEach(() => {
  vi.stubGlobal('fetch', fetchMock)
  setUnauthorizedHandler(null)
})

describe('request: authentication', () => {
  it('relies on the session cookie: sends credentials same-origin and never an Authorization header', async () => {
    fetchMock.mockResolvedValue(json({}))
    await request('/movies')
    const [, init] = call()
    expect(init.credentials).toBe('same-origin')
    expect(init.headers).not.toHaveProperty('Authorization')
  })

  it('adds the CSRF header from the csrf_token cookie on unsafe methods', async () => {
    document.cookie = 'csrf_token=tok123; Path=/'
    fetchMock.mockImplementation(async () => json({})) // a Response body can only be read once
    for (const method of ['POST', 'PUT', 'PATCH', 'DELETE'] as const) {
      await request('/x', { method })
    }
    for (let i = 0; i < 4; i++) expect(call(i)[1].headers['X-CSRF-Token']).toBe('tok123')
  })

  it('does not send the CSRF header on GET', async () => {
    document.cookie = 'csrf_token=tok123; Path=/'
    fetchMock.mockResolvedValue(json({}))
    await request('/movies')
    expect(call()[1].headers).not.toHaveProperty('X-CSRF-Token')
  })

  it('omits the CSRF header when there is no csrf_token cookie (e.g. before login)', async () => {
    fetchMock.mockResolvedValue(json({}))
    await request('/auth/login', { method: 'POST', body: {} })
    expect(call()[1].headers).not.toHaveProperty('X-CSRF-Token')
  })
})

describe('request: building the call', () => {
  it('serialises the query string, skipping empty values', async () => {
    fetchMock.mockResolvedValue(json({}))
    await request('/movies', { query: { page: 2, query: '', genre: undefined, sort: null, q: 'a b' } })
    expect(call()[0]).toBe('/api/movies?page=2&q=a+b')
  })

  it('sends JSON bodies with a content type', async () => {
    fetchMock.mockResolvedValue(json({}))
    await request('/x', { method: 'POST', body: { a: 1 } })
    expect(call()[1].headers['Content-Type']).toBe('application/json')
    expect(call()[1].body).toBe('{"a":1}')
  })

  it('leaves FormData alone so the browser sets the multipart boundary', async () => {
    fetchMock.mockResolvedValue(json({}))
    const form = new FormData()
    form.append('file', new Blob(['x']), 'a.png')
    await request('/x', { method: 'PUT', body: form })
    expect(call()[1].body).toBe(form)
    expect(call()[1].headers).not.toHaveProperty('Content-Type')
  })

  it('resolves undefined for 204 responses', async () => {
    fetchMock.mockResolvedValue(new Response(null, { status: 204 }))
    await expect(request('/x', { method: 'DELETE' })).resolves.toBeUndefined()
  })
})

describe('request: errors', () => {
  it('throws an ApiError carrying status, code and per-field messages', async () => {
    fetchMock.mockResolvedValue(
      json({ code: 'validation_error', message: 'Validation failed', errors: [{ field: 'email', message: 'Taken' }] }, 422),
    )
    const err = await request('/x').catch((e: unknown) => e)
    expect(err).toBeInstanceOf(ApiError)
    expect(err).toMatchObject({ status: 422, code: 'validation_error', message: 'Validation failed', fields: { email: 'Taken' } })
  })

  it('still throws an ApiError when the error body is not JSON', async () => {
    fetchMock.mockResolvedValue(new Response('<html>Bad gateway</html>', { status: 502 }))
    await expect(request('/x')).rejects.toMatchObject({ status: 502, message: 'HTTP 502' })
  })

  it('notifies the unauthorized handler on 401', async () => {
    const handler = vi.fn()
    setUnauthorizedHandler(handler)
    fetchMock.mockResolvedValue(json({ code: 'unauthorized', message: 'no' }, 401))
    await expect(request('/movies')).rejects.toBeInstanceOf(ApiError)
    expect(handler).toHaveBeenCalledTimes(1)
  })

  it('does not treat 401 as an expired session when skipAuthHandling is set', async () => {
    const handler = vi.fn()
    setUnauthorizedHandler(handler)
    fetchMock.mockResolvedValue(json({ code: 'invalid_credentials', message: 'no' }, 401))
    await expect(request('/auth/login', { method: 'POST', skipAuthHandling: true })).rejects.toBeInstanceOf(ApiError)
    expect(handler).not.toHaveBeenCalled()
  })

  it('does not call the handler for other error statuses', async () => {
    const handler = vi.fn()
    setUnauthorizedHandler(handler)
    fetchMock.mockResolvedValue(json({ code: 'forbidden', message: 'no' }, 403))
    await expect(request('/x')).rejects.toBeInstanceOf(ApiError)
    expect(handler).not.toHaveBeenCalled()
  })
})
