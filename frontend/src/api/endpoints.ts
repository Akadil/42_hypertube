import { request, type Schemas } from './client'
import { API_BASE_URL } from './config'

export type User = Schemas['User']
export type RegisterRequest = Schemas['RegisterRequest']
export type LoginRequest = Schemas['LoginRequest']
export type UserUpdate = Schemas['UserUpdate']

export type MovieSummary = Schemas['MovieSummary']
export type MoviePage = Schemas['MoviePage']
export type MovieSort = 'name' | 'popularity' | 'rating' | 'year' | 'genre'

export interface MovieQuery {
  query?: string
  sort?: MovieSort
  order?: 'asc' | 'desc'
  genre?: string
  year_from?: number
  year_to?: number
  rating_min?: number
}

export const moviesApi = {
  list: (q: MovieQuery, page: number, signal?: AbortSignal) =>
    request<MoviePage>('/movies', { query: { ...q, page, limit: 20 }, signal }),
  genres: () => request<string[]>('/movies/genres'),
}

// Auth endpoints answer 401/4xx as part of their normal flow, so they never
// trigger the global "session expired" handling.
export const authApi = {
  /** Who is logged in? Resolves with the user, rejects with 401 when there is no session. */
  session: (signal?: AbortSignal) => request<User>('/users/me', { skipAuthHandling: true, signal }),
  /** Creates the account and starts a session (cookies set by the server). */
  register: (data: RegisterRequest) =>
    request<User>('/auth/register', { method: 'POST', body: data, skipAuthHandling: true }),
  /** Starts a session (cookies set by the server). */
  login: (data: LoginRequest) =>
    request<User>('/auth/login', { method: 'POST', body: data, skipAuthHandling: true }),
  logout: () => request<void>('/auth/logout', { method: 'POST', skipAuthHandling: true }),
  forgotPassword: (email: string) =>
    request<void>('/auth/password/forgot', { method: 'POST', body: { email }, skipAuthHandling: true }),
  resetPassword: (token: string, password: string) =>
    request<void>('/auth/password/reset', { method: 'POST', body: { token, password }, skipAuthHandling: true }),
}

export const usersApi = {
  get: (id: number) => request<User>(`/users/${id}`),
  update: (id: number, data: UserUpdate) => request<User>(`/users/${id}`, { method: 'PATCH', body: data }),
  uploadPicture: (id: number, file: File) => {
    const form = new FormData()
    form.append('file', file)
    return request<{ picture_url?: string }>(`/users/${id}/picture`, { method: 'PUT', body: form })
  },
  deletePicture: (id: number) => request<void>(`/users/${id}/picture`, { method: 'DELETE' }),
}

/**
 * URL that starts an Omniauth flow. Used for a full-page navigation, not fetch:
 * the backend redirects to the provider, then back to `/` with the session cookie set
 * (or to `/login?error=oauth` on failure).
 */
export function oauthUrl(provider: string): string {
  return `${API_BASE_URL}/auth/oauth/${encodeURIComponent(provider)}`
}
