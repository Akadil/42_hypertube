import { delay, http, HttpResponse, type StrictRequest } from 'msw'
import { API_BASE_URL as BASE, CSRF_COOKIE, CSRF_HEADER } from '../api/config'
import { readCookie } from '../lib/cookies'
import { comments, movies, users, watched, type MockUser } from './data'

/** Simulated network latency for the movie list, so loading states are visible. */
const MOVIES_DELAY_MS = 500

const url = (p: string) => `${BASE}${p}`
const err = (status: number, code: string, message: string, extra?: object) =>
  HttpResponse.json({ code, message, ...extra }, { status })

const publicUser = (u: MockUser, includePrivate: boolean) => {
  const { password: _pw, email, language, ...rest } = u
  return includePrivate ? { ...rest, email, language } : rest
}

/*
 * Session emulation
 * -----------------
 * The real backend sets `hypertube_session` as an HttpOnly cookie. A mock running in the
 * page cannot create HttpOnly cookies, so here it is a normal cookie — this is the ONLY
 * behavioural difference, and it exists in mock mode only. The CSRF rule is enforced
 * exactly as the real backend must enforce it.
 */
const SESSION_COOKIE = 'hypertube_session'
const UNSAFE_METHODS = new Set(['POST', 'PUT', 'PATCH', 'DELETE'])

function randomHex(bytes = 16): string {
  return Array.from(crypto.getRandomValues(new Uint8Array(bytes)), (b) => b.toString(16).padStart(2, '0')).join('')
}

function setCookie(name: string, value: string, maxAgeSeconds: number) {
  document.cookie = `${name}=${encodeURIComponent(value)}; Path=/; SameSite=Lax; Max-Age=${maxAgeSeconds}`
}

/** Fresh session id + CSRF token on every login (no session fixation). */
function startSession(u: MockUser) {
  setCookie(SESSION_COOKIE, `mock.${u.id}.${randomHex()}`, 60 * 60 * 24)
  setCookie(CSRF_COOKIE, randomHex(), 60 * 60 * 24)
}

function endSession() {
  setCookie(SESSION_COOKIE, '', 0)
  setCookie(CSRF_COOKIE, '', 0)
}

/** Resolves the caller from a bearer token (API clients) or the session cookie (browser). */
function authUser(req: StrictRequest<unknown>): MockUser | null {
  const bearer = /^Bearer mock-(\d+)$/.exec(req.headers.get('Authorization') ?? '')
  const session = /^mock\.(\d+)\.[0-9a-f]+$/.exec(readCookie(SESSION_COOKIE) ?? '')
  const id = bearer?.[1] ?? session?.[1]
  return (id && users.find((u) => u.id === Number(id))) || null
}

const withMeta = (id: string, userId: number | undefined) => {
  const m = movies.find((x) => x.id === id)!
  return {
    ...m,
    comments_count: comments.filter((c) => c.movie_id === id).length,
    watched: userId ? !!watched.get(userId)?.has(id) : undefined,
  }
}

const toComment = ({ user_id: _u, ...c }: (typeof comments)[number]) => c
const page = <T,>(items: T[], q: URLSearchParams) => {
  const p = Math.max(1, Number(q.get('page') ?? 1))
  const limit = Math.min(100, Math.max(1, Number(q.get('limit') ?? 20)))
  return { slice: items.slice((p - 1) * limit, p * limit), page: p, limit, has_more: p * limit < items.length }
}

export const handlers = [
  // ---------- CSRF (runs first; returning nothing falls through to the real handler) ----------
  http.all(url('/*'), ({ request }) => {
    if (!UNSAFE_METHODS.has(request.method)) return
    const path = new URL(request.url).pathname
    if (path.startsWith(url('/auth/')) || path === url('/oauth/token')) return // unauthenticated endpoints
    if (request.headers.has('Authorization')) return // bearer clients are not exposed to CSRF
    if (!readCookie(SESSION_COOKIE)) return // no session: the route answers 401
    if (request.headers.get(CSRF_HEADER) !== readCookie(CSRF_COOKIE)) {
      return err(403, 'csrf_failed', 'Missing or invalid CSRF token')
    }
  }),

  // ---------- auth ----------
  http.post(url('/oauth/token'), () =>
    HttpResponse.json({ access_token: 'mock-1', token_type: 'Bearer', expires_in: 3600 }),
  ),
  http.post(url('/auth/login'), async ({ request }) => {
    const { username, password } = (await request.json()) as Record<string, string>
    const u = users.find((x) => x.username === username && x.password === password)
    if (!u) return err(401, 'invalid_credentials', 'Invalid username or password')
    startSession(u)
    return HttpResponse.json(publicUser(u, true))
  }),
  http.post(url('/auth/register'), async ({ request }) => {
    const b = (await request.json()) as Record<string, string>
    if (users.some((u) => u.username === b.username)) return err(409, 'conflict', 'Username already taken')
    if (users.some((u) => u.email === b.email)) return err(409, 'conflict', 'Email already registered')
    const u: MockUser = {
      id: Math.max(...users.map((x) => x.id)) + 1,
      username: b.username, email: b.email, password: b.password,
      first_name: b.first_name, last_name: b.last_name, picture_url: null, language: b.language ?? 'en',
    }
    users.push(u)
    startSession(u) // registering logs the new user in
    return HttpResponse.json(publicUser(u, true), { status: 201 })
  }),
  http.post(url('/auth/logout'), () => {
    endSession()
    return new HttpResponse(null, { status: 204 })
  }),
  http.post(url('/auth/password/forgot'), () => new HttpResponse(null, { status: 202 })),
  http.post(url('/auth/password/reset'), async ({ request }) => {
    const { token } = (await request.json()) as Record<string, string>
    return token ? new HttpResponse(null, { status: 204 }) : err(400, 'invalid_token', 'Invalid or expired token')
  }),

  // ---------- users ----------
  http.get(url('/users/me'), ({ request }) => {
    const me = authUser(request)
    return me ? HttpResponse.json(publicUser(me, true)) : err(401, 'unauthorized', 'Unauthorized')
  }),
  http.get(url('/users'), ({ request }) => {
    if (!authUser(request)) return err(401, 'unauthorized', 'Unauthorized')
    return HttpResponse.json(users.map(({ id, username }) => ({ id, username })))
  }),
  http.get(url('/users/:id'), ({ request, params }) => {
    const me = authUser(request)
    if (!me) return err(401, 'unauthorized', 'Unauthorized')
    const u = users.find((x) => x.id === Number(params.id))
    return u ? HttpResponse.json(publicUser(u, u.id === me.id)) : err(404, 'not_found', 'User not found')
  }),
  http.patch(url('/users/:id'), async ({ request, params }) => {
    const me = authUser(request)
    if (!me) return err(401, 'unauthorized', 'Unauthorized')
    if (me.id !== Number(params.id)) return err(403, 'forbidden', 'You can only edit your own profile')
    const patch = (await request.json()) as Partial<MockUser>
    if (patch.username && users.some((u) => u.id !== me.id && u.username === patch.username))
      return err(409, 'conflict', 'Username already taken')
    Object.assign(me, patch)
    return HttpResponse.json(publicUser(me, true))
  }),

  http.put(url('/users/:id/picture'), async ({ request, params }) => {
    const me = authUser(request)
    if (!me) return err(401, 'unauthorized', 'Unauthorized')
    if (me.id !== Number(params.id)) return err(403, 'forbidden', 'You can only edit your own profile')
    const file = (await request.formData()).get('file')
    if (!(file instanceof File)) return err(400, 'bad_request', 'Missing file')
    if (!['image/png', 'image/jpeg', 'image/webp'].includes(file.type)) return err(415, 'unsupported_media_type', 'Unsupported image type')
    if (file.size > 2 * 1024 * 1024) return err(413, 'payload_too_large', 'File too large')
    const bytes = new Uint8Array(await file.arrayBuffer())
    let bin = ''
    for (const b of bytes) bin += String.fromCharCode(b)
    me.picture_url = `data:${file.type};base64,${btoa(bin)}`
    return HttpResponse.json({ picture_url: me.picture_url })
  }),
  http.delete(url('/users/:id/picture'), ({ request, params }) => {
    const me = authUser(request)
    if (!me) return err(401, 'unauthorized', 'Unauthorized')
    if (me.id !== Number(params.id)) return err(403, 'forbidden', 'You can only edit your own profile')
    me.picture_url = null
    return new HttpResponse(null, { status: 204 })
  }),

  // ---------- movies ----------
  http.get(url('/movies/genres'), ({ request }) =>
    authUser(request)
      ? HttpResponse.json([...new Set(movies.flatMap((m) => m.genres ?? []))].sort())
      : err(401, 'unauthorized', 'Unauthorized'),
  ),
  http.get(url('/movies'), async ({ request }) => {
    await delay(MOVIES_DELAY_MS)
    const me = authUser(request)
    const q = new URL(request.url).searchParams
    const search = q.get('query')?.toLowerCase()
    // Anonymous callers only get the front page (top movies)
    if (!me && (search || q.get('sort') || q.get('genre'))) return err(401, 'unauthorized', 'Unauthorized')

    let list = [...movies]
    if (search) list = list.filter((m) => m.name.toLowerCase().includes(search))
    const genre = q.get('genre')
    if (genre) list = list.filter((m) => m.genres?.includes(genre))
    const num = (k: string) => (q.get(k) ? Number(q.get(k)) : undefined)
    const [yf, yt, rmin, rmax] = [num('year_from'), num('year_to'), num('rating_min'), num('rating_max')]
    list = list.filter(
      (m) =>
        (yf === undefined || (m.year ?? 0) >= yf) && (yt === undefined || (m.year ?? 0) <= yt) &&
        (rmin === undefined || (m.rating ?? 0) >= rmin) && (rmax === undefined || (m.rating ?? 0) <= rmax),
    )
    const sort = q.get('sort') ?? (search ? 'name' : 'popularity')
    const dir = q.get('order') === 'desc' ? -1 : 1
    const key = {
      name: (m: (typeof list)[number]) => m.name,
      popularity: (m: (typeof list)[number]) => -m.popularity,
      rating: (m: (typeof list)[number]) => m.rating ?? 0,
      year: (m: (typeof list)[number]) => m.year ?? 0,
      genre: (m: (typeof list)[number]) => m.genres?.[0] ?? '',
    }[sort] ?? ((m: (typeof list)[number]) => m.name)
    list.sort((a, b) => (key(a) > key(b) ? 1 : key(a) < key(b) ? -1 : 0) * dir)

    const { slice, ...meta } = page(list, q)
    const items = slice.map((m) => {
      const full = withMeta(m.id, me?.id)
      return { id: full.id, name: full.name, year: full.year, rating: full.rating, cover_url: full.cover_url, ...(me ? { watched: full.watched } : {}) }
    })
    return HttpResponse.json({ items, ...meta })
  }),
  http.get(url('/movies/:id'), ({ request, params }) => {
    const me = authUser(request)
    if (!me) return err(401, 'unauthorized', 'Unauthorized')
    return movies.some((m) => m.id === params.id)
      ? HttpResponse.json(withMeta(String(params.id), me.id))
      : err(404, 'not_found', 'Movie not found')
  }),
  http.put(url('/movies/:id/watched'), ({ request, params }) => {
    const me = authUser(request)
    if (!me) return err(401, 'unauthorized', 'Unauthorized')
    if (!movies.some((m) => m.id === params.id)) return err(404, 'not_found', 'Movie not found')
    watched.set(me.id, (watched.get(me.id) ?? new Set()).add(String(params.id)))
    return new HttpResponse(null, { status: 204 })
  }),
  http.delete(url('/movies/:id/watched'), ({ request, params }) => {
    const me = authUser(request)
    if (!me) return err(401, 'unauthorized', 'Unauthorized')
    watched.get(me.id)?.delete(String(params.id))
    return new HttpResponse(null, { status: 204 })
  }),
  http.get(url('/movies/:id/status'), ({ request }) =>
    authUser(request) ? HttpResponse.json({ state: 'ready_to_stream', progress: 0.1, peers: 12, download_speed: 850000 }) : err(401, 'unauthorized', 'Unauthorized'),
  ),
  http.get(url('/movies/:id/subtitles/:lang'), () =>
    new HttpResponse('WEBVTT\n\n00:00:01.000 --> 00:00:04.000\nMock subtitle line.\n', { headers: { 'Content-Type': 'text/vtt' } }),
  ),

  // ---------- comments ----------
  http.get(url('/comments'), ({ request }) => {
    if (!authUser(request)) return err(401, 'unauthorized', 'Unauthorized')
    const sorted = [...comments].sort((a, b) => b.date.localeCompare(a.date))
    return HttpResponse.json(page(sorted, new URL(request.url).searchParams).slice.map(toComment))
  }),
  http.get(url('/movies/:movieId/comments'), ({ request, params }) => {
    if (!authUser(request)) return err(401, 'unauthorized', 'Unauthorized')
    if (!movies.some((m) => m.id === params.movieId)) return err(404, 'not_found', 'Movie not found')
    const list = comments.filter((c) => c.movie_id === params.movieId).sort((a, b) => b.date.localeCompare(a.date))
    return HttpResponse.json(page(list, new URL(request.url).searchParams).slice.map(toComment))
  }),
  http.post(url('/movies/:movieId/comments'), async ({ request, params }) => createComment(request, String(params.movieId))),
  http.post(url('/comments'), async ({ request }) => createComment(request)),
  http.get(url('/comments/:id'), ({ request, params }) => {
    if (!authUser(request)) return err(401, 'unauthorized', 'Unauthorized')
    const c = comments.find((x) => x.id === Number(params.id))
    return c ? HttpResponse.json(toComment(c)) : err(404, 'not_found', 'Comment not found')
  }),
  http.patch(url('/comments/:id'), async ({ request, params }) => {
    const me = authUser(request)
    if (!me) return err(401, 'unauthorized', 'Unauthorized')
    const c = comments.find((x) => x.id === Number(params.id))
    if (!c) return err(404, 'not_found', 'Comment not found')
    if (c.user_id !== me.id) return err(403, 'forbidden', 'Not your comment')
    const { comment } = (await request.json()) as { comment?: string }
    if (!comment?.trim()) return err(422, 'validation_error', 'Validation failed', { errors: [{ field: 'comment', message: 'Required' }] })
    c.comment = comment
    return HttpResponse.json(toComment(c))
  }),
  http.delete(url('/comments/:id'), ({ request, params }) => {
    const me = authUser(request)
    if (!me) return err(401, 'unauthorized', 'Unauthorized')
    const i = comments.findIndex((x) => x.id === Number(params.id))
    if (i < 0) return err(404, 'not_found', 'Comment not found')
    if (comments[i].user_id !== me.id) return err(403, 'forbidden', 'Not your comment')
    comments.splice(i, 1)
    return new HttpResponse(null, { status: 204 })
  }),
]

async function createComment(request: StrictRequest<unknown>, pathMovieId?: string) {
  const me = authUser(request)
  if (!me) return err(401, 'unauthorized', 'Unauthorized')
  const b = (await request.json()) as { comment?: string; movie_id?: string }
  const movieId = pathMovieId ?? b.movie_id
  if (!movieId || !movies.some((m) => m.id === movieId)) return err(404, 'not_found', 'Movie not found')
  if (!b.comment?.trim()) return err(422, 'validation_error', 'Validation failed', { errors: [{ field: 'comment', message: 'Required' }] })
  const c = {
    id: Math.max(0, ...comments.map((x) => x.id)) + 1,
    comment: b.comment, username: me.username, user_id: me.id, movie_id: movieId, date: new Date().toISOString(),
  }
  comments.push(c)
  return HttpResponse.json(toComment(c), { status: 201, headers: { Location: `${BASE}/comments/${c.id}` } })
}
