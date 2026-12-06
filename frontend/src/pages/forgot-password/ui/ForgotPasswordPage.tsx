import { useTranslation } from 'react-i18next'
import { Link } from 'react-router-dom'
import { ForgotPasswordForm } from '@/features/auth'

export function ForgotPasswordPage() {
  const { t } = useTranslation()
  return (
    <div className="mx-auto max-w-sm space-y-4">
      <h1 className="text-2xl font-semibold">{t('auth.forgotTitle')}</h1>
      <p className="text-sm text-zinc-400">{t('auth.forgotHelp')}</p>
      <ForgotPasswordForm />
      <Link to="/login" className="text-sm text-indigo-400 hover:underline">
        {t('nav.login')}
      </Link>
    </div>
  )
}
