import { useTranslation } from 'react-i18next'
import { Navigate, Outlet, useLocation } from 'react-router-dom'
import { useAuth } from '../auth/context'

function Loading() {
  const { t } = useTranslation()
  return <p className="text-zinc-400">{t('common.loading')}</p>
}

/** Library, video and profile pages: authenticated users only. */
export function RequireAuth() {
  const { user, loading } = useAuth()
  const location = useLocation()
  if (loading) return <Loading />
  if (!user) return <Navigate to="/login" replace state={{ from: location.pathname + location.search }} />
  return <Outlet />
}

/** Login / register pages: bounce already-authenticated users to the library. */
export function GuestOnly() {
  const { user, loading } = useAuth()
  if (loading) return <Loading />
  if (user) return <Navigate to="/" replace />
  return <Outlet />
}
