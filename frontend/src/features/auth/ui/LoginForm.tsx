import { useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { useAuth } from '@/entities/user'
import { ApiError } from '@/shared/api'
import { rules, validate, type Errors } from '@/shared/lib'
import { FormField, FormMessage, SubmitButton } from '@/shared/ui'

interface Props {
  /** Called after a successful login (the page decides where to go). */
  onSuccess: () => void
  /** The backend redirected back here after a failed Omniauth flow. */
  oauthFailed?: boolean
}

export function LoginForm({ onSuccess, oauthFailed }: Props) {
  const { t } = useTranslation()
  const { login } = useAuth()

  const [values, setValues] = useState({ username: '', password: '' })
  const [errors, setErrors] = useState<Errors<'username' | 'password'>>({})
  const [formError, setFormError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  async function onSubmit(e: FormEvent) {
    e.preventDefault()
    setFormError(null)
    const errs = validate(values, { username: rules.required, password: rules.required }, t)
    setErrors(errs)
    if (Object.keys(errs).length) return

    setBusy(true)
    try {
      await login({ username: values.username.trim(), password: values.password })
      onSuccess()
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
  )
}
