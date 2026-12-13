import { useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { rules } from '@/shared/lib'
import { FormField, FormMessage, SubmitButton } from '@/shared/ui'
import { authApi } from '../api/authApi'

export function ForgotPasswordForm() {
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
    <>
      {status === 'sent' && <FormMessage kind="success">{t('auth.forgotSent')}</FormMessage>}
      {status === 'failed' && <FormMessage kind="error">{t('errors.generic')}</FormMessage>}
      <form onSubmit={onSubmit} noValidate className="space-y-4">
        <FormField label={t('auth.email')} type="email" autoComplete="email" value={email} error={error} onChange={(e) => setEmail(e.target.value)} />
        <SubmitButton busy={status === 'busy'}>{t('auth.sendLink')}</SubmitButton>
      </form>
    </>
  )
}
