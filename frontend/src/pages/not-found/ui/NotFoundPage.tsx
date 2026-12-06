import { useTranslation } from 'react-i18next'

export function NotFoundPage() {
  const { t } = useTranslation()
  return <p className="text-zinc-400">{t('errors.notFound')}</p>
}
