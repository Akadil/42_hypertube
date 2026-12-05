import { createContext, useContext } from 'react'
import type { LoginRequest, RegisterRequest, User } from '../api/endpoints'

export interface AuthState {
  /** The logged-in user, or null when there is no session. */
  user: User | null
  /** true until the initial session check has answered */
  loading: boolean
  login: (data: LoginRequest) => Promise<void>
  /** Creates the account; the server logs the new user in. */
  register: (data: RegisterRequest) => Promise<void>
  logout: () => Promise<void>
  /** Replace the cached user after a profile update. */
  setUser: (user: User) => void
}

export const AuthContext = createContext<AuthState | null>(null)

export function useAuth(): AuthState {
  const ctx = useContext(AuthContext)
  if (!ctx) throw new Error('useAuth must be used inside <AuthProvider>')
  return ctx
}
