import { request } from '@/shared/api'
import type { LoginRequest, RegisterRequest, User, UserUpdate } from '../model/types'

export const userApi = {
  get: (id: number, signal?: AbortSignal) => request<User>(`/users/${id}`, { signal }),
  update: (id: number, data: UserUpdate) => request<User>(`/users/${id}`, { method: 'PATCH', body: data }),
  uploadPicture: (id: number, file: File) => {
    const form = new FormData()
    form.append('file', file)
    return request<{ picture_url?: string }>(`/users/${id}/picture`, { method: 'PUT', body: form })
  },
  deletePicture: (id: number) => request<void>(`/users/${id}/picture`, { method: 'DELETE' }),
}

// Session endpoints answer 401/4xx as part of their normal flow, so they never trigger the
// global "session expired" handling (`skipAuthHandling`).
export const sessionApi = {
  /** Who is logged in? Resolves with the user, rejects with 401 when there is no session. */
  current: (signal?: AbortSignal) => request<User>('/users/me', { skipAuthHandling: true, signal }),
  /** Creates the account and starts a session (cookies set by the server). */
  register: (data: RegisterRequest) =>
    request<User>('/auth/register', { method: 'POST', body: data, skipAuthHandling: true }),
  /** Starts a session (cookies set by the server). */
  login: (data: LoginRequest) =>
    request<User>('/auth/login', { method: 'POST', body: data, skipAuthHandling: true }),
  logout: () => request<void>('/auth/logout', { method: 'POST', skipAuthHandling: true }),
}
