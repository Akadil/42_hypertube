import { useTranslation } from 'react-i18next'
import { Link, useLocation, useNavigate, useSearchParams } from 'react-router-dom'
import { LoginForm, OAuthButtons, safeRedirect } from '@/features/auth'

export function LoginPage() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const location = useLocation()
  const [params] = useSearchParams()
  const from = safeRedirect((location.state as { from?: unknown } | null)?.from)

  return (
    <div className="mx-auto max-w-sm space-y-4">
      <h1 className="text-2xl font-semibold">{t('auth.loginTitle')}</h1>
      <LoginForm
        onSuccess={() => navigate(from, { replace: true })}
        // The backend redirects to /login?error=oauth when an Omniauth flow fails
        oauthFailed={params.get('error') === 'oauth'}
      />
      <OAuthButtons />
      <p className="text-sm text-zinc-400">
        <Link to="/forgot-password" className="text-indigo-400 hover:underline">
          {t('auth.forgotLink')}
        </Link>
        {' · '}
        {t('auth.noAccount')}{' '}
        <Link to="/register" className="text-indigo-400 hover:underline">
          {t('nav.register')}
        </Link>
      </p>
    </div>
  )
}
