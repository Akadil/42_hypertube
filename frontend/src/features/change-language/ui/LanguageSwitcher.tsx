import { useTranslation } from 'react-i18next'
import { useAuth, userApi } from '@/entities/user'
import { LANGUAGES, setLanguage } from '@/shared/i18n'

/** Changes the UI language; for logged-in users the choice is saved to their account. */
export function LanguageSwitcher() {
  const { t, i18n } = useTranslation()
  const { user, setUser } = useAuth()

  function onChange(lang: string) {
    setLanguage(lang)
    if (user && lang !== user.language) {
      userApi
        .update(user.id, { language: lang })
        .then(setUser)
        .catch(() => {
          /* the UI language still changes locally */
        })
    }
  }

  return (
    <select
      aria-label={t('common.language')}
      value={i18n.language}
      onChange={(e) => onChange(e.target.value)}
      className="rounded border border-zinc-700 bg-zinc-900 px-2 py-1"
    >
      {Object.entries(LANGUAGES).map(([code, name]) => (
        <option key={code} value={code}>
          {name}
        </option>
      ))}
    </select>
  )
}
