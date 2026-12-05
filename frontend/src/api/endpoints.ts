import { request, type Schemas } from './client'

export type User = Schemas['User']
export type RegisterRequest = Schemas['RegisterRequest']
export type UserUpdate = Schemas['UserUpdate']
export type AuthResponse = Schemas['AuthResponse']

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

export const authApi = {
  register: (data: RegisterRequest) =>
    request<User>('/auth/register', { method: 'POST', body: data, skipAuthHandling: true }),
  login: (data: Schemas['LoginRequest']) =>
    request<AuthResponse>('/auth/login', { method: 'POST', body: data, skipAuthHandling: true }),
  logout: () => request<void>('/auth/logout', { method: 'POST', skipAuthHandling: true }),
  forgotPassword: (email: string) =>
    request<void>('/auth/password/forgot', { method: 'POST', body: { email } }),
  resetPassword: (token: string, password: string) =>
    request<void>('/auth/password/reset', { method: 'POST', body: { token, password } }),
}

export const usersApi = {
  me: () => request<User>('/users/me'),
  get: (id: number) => request<User>(`/users/${id}`),
  update: (id: number, data: UserUpdate) => request<User>(`/users/${id}`, { method: 'PATCH', body: data }),
  uploadPicture: (id: number, file: File) => {
    const form = new FormData()
    form.append('file', file)
    return request<{ picture_url?: string }>(`/users/${id}/picture`, { method: 'PUT', body: form })
  },
  deletePicture: (id: number) => request<void>(`/users/${id}/picture`, { method: 'DELETE' }),
}

/** Full URL to start an Omniauth flow (browser navigation, not fetch). */
export function oauthUrl(provider: string): string {
  const base = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? '/api'
  return `${base}/auth/oauth/${provider}`
}
