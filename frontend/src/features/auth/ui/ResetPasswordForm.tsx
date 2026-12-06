import { useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { Link } from 'react-router-dom'
import { ApiError } from '@/shared/api'
import { rules } from '@/shared/lib'
import { FormField, FormMessage, SubmitButton } from '@/shared/ui'
import { authApi } from '../api/authApi'

/** `token` is the single-use token from the emailed reset link. */
export function ResetPasswordForm({ token }: { token: string }) {
  const { t } = useTranslation()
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

  if (done) {
    return (
      <>
        <FormMessage kind="success">{t('auth.resetDone')}</FormMessage>
        <Link to="/login" className="text-indigo-400 hover:underline">
          {t('nav.login')}
        </Link>
      </>
    )
  }

  return (
    <form onSubmit={onSubmit} noValidate className="space-y-4">
      {formError && <FormMessage kind="error">{formError}</FormMessage>}
      <FormField label={t('auth.newPassword')} type="password" autoComplete="new-password" value={password} error={error} onChange={(e) => setPassword(e.target.value)} />
      <SubmitButton busy={busy}>{t('common.submit')}</SubmitButton>
    </form>
  )
}
