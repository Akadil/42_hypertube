import { useTranslation } from 'react-i18next'
import { Link } from 'react-router-dom'
import { useAuth } from '@/entities/user'
import { LogoutButton } from '@/features/auth'
import { LanguageSwitcher } from '@/features/change-language'

export function Header() {
  const { t } = useTranslation()
  const { user } = useAuth()

  return (
    <header className="border-b border-zinc-800 bg-zinc-900">
      <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-3 px-4 py-3">
        <Link to="/" className="text-xl font-bold tracking-tight text-indigo-400">
          Hypertube
        </Link>
        <nav className="flex flex-wrap items-center gap-3 text-sm">
          <LanguageSwitcher />
          {user ? (
            <>
              <Link to="/" className="hover:text-indigo-300">
                {t('nav.library')}
              </Link>
              <Link to="/profile" className="hover:text-indigo-300">
                {t('nav.profile')}
              </Link>
              <LogoutButton />
            </>
          ) : (
            <>
              <Link to="/login" className="hover:text-indigo-300">
                {t('nav.login')}
              </Link>
              <Link to="/register" className="rounded bg-indigo-600 px-3 py-1 text-white hover:bg-indigo-500">
                {t('nav.register')}
              </Link>
            </>
          )}
        </nav>
      </div>
    </header>
  )
}
