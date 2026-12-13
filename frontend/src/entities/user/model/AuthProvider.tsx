import { useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react'
import { setUnauthorizedHandler } from '@/shared/api'
import { setLanguage } from '@/shared/i18n'
import { sessionApi } from '../api/userApi'
import { AuthContext } from './context'
import type { LoginRequest, RegisterRequest, User } from './types'

/**
 * Holds who is logged in. The credential itself is an HttpOnly cookie managed by the
 * browser and the server; this provider only mirrors the resulting user object.
 */
export function AuthProvider({ children }: { children: ReactNode }) {
  const queryClient = useQueryClient()
  const [user, setUser] = useState<User | null>(null)
  const [loading, setLoading] = useState(true)

  /** Forget everything tied to the previous user (state + cached server data). */
  const resetClientState = useCallback(() => {
    setUser(null)
    queryClient.clear()
  }, [queryClient])

  // On start, ask the server whether a session cookie is present and valid
  useEffect(() => {
    const controller = new AbortController()
    sessionApi
      .current(controller.signal)
      .then(setUser)
      .catch(() => {
        /* 401 = not logged in; abort or network errors also leave the user logged out */
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false)
      })
    return () => controller.abort()
  }, [])

  // A 401 on any protected call means the session expired or was revoked
  useEffect(() => {
    setUnauthorizedHandler(resetClientState)
    return () => setUnauthorizedHandler(null)
  }, [resetClientState])

  const login = useCallback(
    async (data: LoginRequest) => {
      queryClient.clear() // never show data cached for a previous user
      setUser(await sessionApi.login(data))
    },
    [queryClient],
  )

  const register = useCallback(
    async (data: RegisterRequest) => {
      queryClient.clear()
      setUser(await sessionApi.register(data))
    },
    [queryClient],
  )

  const logout = useCallback(async () => {
    try {
      await sessionApi.logout()
    } catch {
      /* the server session may already be gone; clear the client either way */
    }
    resetClientState()
  }, [resetClientState])

  // The user's saved language preference applies as soon as they are known
  const preferredLang = user?.language
  useEffect(() => {
    if (preferredLang) setLanguage(preferredLang)
  }, [preferredLang])

  const value = useMemo(
    () => ({ user, loading, login, register, logout, setUser }),
    [user, loading, login, register, logout],
  )
  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}
