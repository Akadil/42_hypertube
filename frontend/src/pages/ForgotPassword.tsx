import { useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { Link } from 'react-router-dom'
import { authApi } from '../api/endpoints'
import { FormField, FormMessage, SubmitButton } from '../components/FormField'
import { rules } from '../lib/validation'

export default function ForgotPassword() {
  const { t } = useTranslation()
  const [email, setEmail] = useState('')
  const [error, setError] = useState<string | undefined>()
  const [status, setStatus] = useState<'idle' | 'busy' | 'sent' | 'failed'>('idle')

  async function onSubmit(e: FormEvent) {
    e.preventDefault()
    const msg = rules.email(email, t)
    setError(msg ?? undefined)
    if (msg) return
    setStatus('busy')
    try {
      await authApi.forgotPassword(email.trim())
      setStatus('sent')
    } catch {
      setStatus('failed')
    }
  }

  return (
    <div className="mx-auto max-w-sm space-y-4">
      <h1 className="text-2xl font-semibold">{t('auth.forgotTitle')}</h1>
      <p className="text-sm text-zinc-400">{t('auth.forgotHelp')}</p>
      {status === 'sent' && <FormMessage kind="success">{t('auth.forgotSent')}</FormMessage>}
      {status === 'failed' && <FormMessage kind="error">{t('errors.generic')}</FormMessage>}
      <form onSubmit={onSubmit} noValidate className="space-y-4">
        <FormField label={t('auth.email')} type="email" autoComplete="email" value={email} error={error} onChange={(e) => setEmail(e.target.value)} />
        <SubmitButton busy={status === 'busy'}>{t('auth.sendLink')}</SubmitButton>
      </form>
      <Link to="/login" className="text-sm text-indigo-400 hover:underline">
        {t('nav.login')}
      </Link>
    </div>
  )
}
