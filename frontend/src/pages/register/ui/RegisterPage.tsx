import { useTranslation } from 'react-i18next'
import { Link, useNavigate } from 'react-router-dom'
import { OAuthButtons, RegisterForm } from '@/features/auth'

export function RegisterPage() {
  const { t } = useTranslation()
  const navigate = useNavigate()

  return (
    <div className="mx-auto max-w-sm space-y-4">
      <h1 className="text-2xl font-semibold">{t('auth.registerTitle')}</h1>
      <RegisterForm onSuccess={() => navigate('/', { replace: true })} />
      <OAuthButtons />
      <p className="text-sm text-zinc-400">
        {t('auth.haveAccount')}{' '}
        <Link to="/login" className="text-indigo-400 hover:underline">
          {t('nav.login')}
        </Link>
      </p>
    </div>
  )
}
