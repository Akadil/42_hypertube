import { useTranslation } from 'react-i18next'

export function Footer() {
  const { t } = useTranslation()
  return (
    <footer className="border-t border-zinc-800 py-4 text-center text-sm text-zinc-500">{t('footer.rights')}</footer>
  )
}
