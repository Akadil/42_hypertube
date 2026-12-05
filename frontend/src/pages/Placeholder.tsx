import { useTranslation } from 'react-i18next'

/** Temporary page until the real feature is built. */
export default function Placeholder({ title }: { title: string }) {
  const { t } = useTranslation()
  return (
    <div>
      <h1 className="text-2xl font-semibold">{title}</h1>
      <p className="mt-2 text-zinc-400">{t('placeholder.soon')}</p>
    </div>
  )
}
