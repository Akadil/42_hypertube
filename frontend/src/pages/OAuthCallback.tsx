import { useEffect, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useNavigate } from 'react-router-dom'
import { useAuth } from '../auth/context'
import { FormMessage } from '../components/FormField'

/**
 * The backend finishes the Omniauth flow by redirecting here with the access token
 * in the URL fragment (`/auth/callback#access_token=...`). A fragment is never sent to
 * servers or written to access logs. It is removed from the address bar immediately.
 */
export default function OAuthCallback() {
  const { t } = useTranslation()
  const { loginWithToken } = useAuth()
  const navigate = useNavigate()
  const [token] = useState(() => new URLSearchParams(window.location.hash.slice(1)).get('access_token'))
  const [rejected, setRejected] = useState(false)
  const ran = useRef(false)

  useEffect(() => {
    if (ran.current) return
    ran.current = true
    history.replaceState(null, '', window.location.pathname)
    if (!token) return
    loginWithToken(token)
      .then(() => navigate('/', { replace: true }))
      .catch(() => setRejected(true))
  }, [token, loginWithToken, navigate])

  if (!token || rejected) {
    return (
      <div className="mx-auto max-w-sm space-y-4">
        <FormMessage kind="error">{t('auth.oauthFailed')}</FormMessage>
        <Link to="/login" className="text-indigo-400 hover:underline">
          {t('nav.login')}
        </Link>
      </div>
    )
  }
  return <p className="text-zinc-400">{t('common.loading')}</p>
}
