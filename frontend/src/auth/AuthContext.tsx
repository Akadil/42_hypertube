import { useQueryClient } from '@tanstack/react-query'
import { useCallback, useEffect, useMemo, useState, type ReactNode } from 'react'
import { authApi, usersApi, type User } from '../api/endpoints'
import { setUnauthorizedHandler, tokenStore } from '../api/client'
import { setLanguage } from '../i18n'
import { AuthContext } from './context'

export function AuthProvider({ children }: { children: ReactNode }) {
  const queryClient = useQueryClient()
  const [user, setUser] = useState<User | null>(null)
  const [loading, setLoading] = useState<boolean>(() => tokenStore.get() !== null)

  const clearSession = useCallback(() => {
    tokenStore.clear()
    setUser(null)
    queryClient.clear()
  }, [queryClient])

  // Restore the session from a stored token
  useEffect(() => {
    if (!tokenStore.get()) return
    let cancelled = false
    usersApi
      .me()
      .then((u) => !cancelled && setUser(u))
      .catch(() => !cancelled && clearSession())
      .finally(() => !cancelled && setLoading(false))
    return () => {
      cancelled = true
    }
  }, [clearSession])

  // Any 401 on an authenticated call ends the session
  useEffect(() => {
    setUnauthorizedHandler(clearSession)
    return () => setUnauthorizedHandler(null)
  }, [clearSession])

  const login = useCallback(async (username: string, password: string) => {
    const res = await authApi.login({ username, password })
    tokenStore.set(res.access_token)
    setUser(res.user)
  }, [])

  const loginWithToken = useCallback(async (token: string) => {
    tokenStore.set(token)
    try {
      setUser(await usersApi.me())
    } catch (e) {
      tokenStore.clear()
      throw e
    }
  }, [])

  const logout = useCallback(async () => {
    try {
      await authApi.logout()
    } catch {
      /* clear locally even if the server call fails */
    }
    clearSession()
  }, [clearSession])

  // The user's saved language preference applies as soon as they are known
  const preferredLang = user?.language
  useEffect(() => {
    if (preferredLang) setLanguage(preferredLang)
  }, [preferredLang])

  const value = useMemo(
    () => ({ user, loading, login, loginWithToken, logout, setUser }),
    [user, loading, login, loginWithToken, logout],
  )
  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>
}
