import { useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useSearchParams } from 'react-router-dom'
import { ApiError } from '../api/client'
import { authApi } from '../api/endpoints'
import { FormField, FormMessage, SubmitButton } from '../components/FormField'
import { rules } from '../lib/validation'

export default function ResetPassword() {
  const { t } = useTranslation()
  const [params] = useSearchParams()
  const token = params.get('token') ?? ''
  const [password, setPassword] = useState('')
  const [error, setError] = useState<string | undefined>()
  const [formError, setFormError] = useState<string | null>(null)
  const [done, setDone] = useState(false)
  const [busy, setBusy] = useState(false)

  async function onSubmit(e: FormEvent) {
    e.preventDefault()
    setFormError(null)
    const msg = rules.password(password, t)
    setError(msg ?? undefined)
    if (msg) return
    setBusy(true)
    try {
      await authApi.resetPassword(token, password)
      setDone(true)
    } catch (err) {
      setFormError(err instanceof ApiError && err.status === 400 ? err.message : t('errors.generic'))
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="mx-auto max-w-sm space-y-4">
      <h1 className="text-2xl font-semibold">{t('auth.resetTitle')}</h1>
      {done ? (
        <>
          <FormMessage kind="success">{t('auth.resetDone')}</FormMessage>
          <Link to="/login" className="text-indigo-400 hover:underline">
            {t('nav.login')}
          </Link>
        </>
      ) : (
        <form onSubmit={onSubmit} noValidate className="space-y-4">
          {formError && <FormMessage kind="error">{formError}</FormMessage>}
          <FormField label={t('auth.newPassword')} type="password" autoComplete="new-password" value={password} error={error} onChange={(e) => setPassword(e.target.value)} />
          <SubmitButton busy={busy}>{t('common.submit')}</SubmitButton>
        </form>
      )}
    </div>
  )
}
