import { createContext, useContext } from 'react'
import type { User } from '../api/endpoints'

export interface AuthState {
  user: User | null
  /** true while the stored token is being checked on first load */
  loading: boolean
  login: (username: string, password: string) => Promise<void>
  /** Used by the Omniauth callback page after receiving a token. */
  loginWithToken: (token: string) => Promise<void>
  logout: () => Promise<void>
  setUser: (user: User) => void
}

export const AuthContext = createContext<AuthState | null>(null)

export function useAuth(): AuthState {
  const ctx = useContext(AuthContext)
  if (!ctx) throw new Error('useAuth must be used inside <AuthProvider>')
  return ctx
}
