import { useTranslation } from 'react-i18next'
import { useAuth } from '@/entities/user'

/** One-click logout, usable from any page. */
export function LogoutButton() {
  const { t } = useTranslation()
  const { logout } = useAuth()
  return (
    <button type="button" onClick={() => void logout()} className="rounded bg-zinc-800 px-3 py-1 hover:bg-zinc-700">
      {t('auth.logout')}
    </button>
  )
}
