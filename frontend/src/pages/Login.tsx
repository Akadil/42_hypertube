import { useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useLocation, useNavigate, useSearchParams } from 'react-router-dom'
import { ApiError } from '../api/client'
import { useAuth } from '../auth/context'
import { OAuthButtons } from '../components/OAuthButtons'
import { FormField, FormMessage, SubmitButton } from '../components/FormField'
import { rules, validate, type Errors } from '../lib/validation'

/** Only allow in-app paths as post-login destinations (prevents open redirects). */
function safeRedirect(path: unknown): string {
  return typeof path === 'string' && path.startsWith('/') && !path.startsWith('//') ? path : '/'
}

export default function Login() {
  const { t } = useTranslation()
  const { login } = useAuth()
  const navigate = useNavigate()
  const location = useLocation()
  const [params] = useSearchParams()
  const from = safeRedirect((location.state as { from?: unknown } | null)?.from)
  // Set by the backend when an Omniauth flow fails (redirect to /login?error=oauth)
  const oauthFailed = params.get('error') === 'oauth'

  const [values, setValues] = useState({ username: '', password: '' })
  const [errors, setErrors] = useState<Errors<'username' | 'password'>>({})
  const [formError, setFormError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  async function onSubmit(e: FormEvent) {
    e.preventDefault()
    setFormError(null)
    const errs = validate(
      values,
      { username: rules.required, password: rules.required },
      t,
    )
    setErrors(errs)
    if (Object.keys(errs).length) return

    setBusy(true)
    try {
      await login({ username: values.username.trim(), password: values.password })
      navigate(from, { replace: true })
    } catch (err) {
      const status = err instanceof ApiError ? err.status : 0
      setFormError(
        status === 401 ? t('auth.invalidCredentials') : status === 429 ? t('auth.tooManyAttempts') : t('errors.generic'),
      )
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="mx-auto max-w-sm space-y-4">
      <h1 className="text-2xl font-semibold">{t('auth.loginTitle')}</h1>
      <form onSubmit={onSubmit} noValidate className="space-y-4">
        {oauthFailed && !formError && <FormMessage kind="error">{t('auth.oauthFailed')}</FormMessage>}
        {formError && <FormMessage kind="error">{formError}</FormMessage>}
        <FormField
          label={t('auth.username')}
          autoComplete="username"
          value={values.username}
          error={errors.username}
          onChange={(e) => setValues({ ...values, username: e.target.value })}
        />
        <FormField
          label={t('auth.password')}
          type="password"
          autoComplete="current-password"
          value={values.password}
          error={errors.password}
          onChange={(e) => setValues({ ...values, password: e.target.value })}
        />
        <SubmitButton busy={busy}>{t('nav.login')}</SubmitButton>
      </form>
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
