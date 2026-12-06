import { request } from '@/shared/api'

// Password reset endpoints answer 4xx in their normal flow: never trigger "session expired".
export const authApi = {
  forgotPassword: (email: string) =>
    request<void>('/auth/password/forgot', { method: 'POST', body: { email }, skipAuthHandling: true }),
  resetPassword: (token: string, password: string) =>
    request<void>('/auth/password/reset', { method: 'POST', body: { token, password }, skipAuthHandling: true }),
}
