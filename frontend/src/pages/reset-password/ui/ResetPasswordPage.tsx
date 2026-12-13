import { useTranslation } from 'react-i18next'
import { useSearchParams } from 'react-router-dom'
import { ResetPasswordForm } from '@/features/auth'

export function ResetPasswordPage() {
  const { t } = useTranslation()
  const [params] = useSearchParams()
  return (
    <div className="mx-auto max-w-sm space-y-4">
      <h1 className="text-2xl font-semibold">{t('auth.resetTitle')}</h1>
      <ResetPasswordForm token={params.get('token') ?? ''} />
    </div>
  )
}
