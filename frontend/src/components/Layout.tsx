import { useTranslation } from 'react-i18next'
import { Link, Outlet } from 'react-router-dom'
import { usersApi } from '../api/endpoints'
import { useAuth } from '../auth/context'
import { LANGUAGES, setLanguage } from '../i18n'

function Header() {
  const { t, i18n } = useTranslation()
  const { user, logout, setUser } = useAuth()

  function onLanguage(lang: string) {
    setLanguage(lang)
    if (user && lang !== user.language) {
      usersApi
        .update(user.id, { language: lang })
        .then(setUser)
        .catch(() => {
          /* the UI language still changes locally */
        })
    }
  }

  return (
    <header className="border-b border-zinc-800 bg-zinc-900">
      <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-3 px-4 py-3">
        <Link to="/" className="text-xl font-bold tracking-tight text-indigo-400">
          Hypertube
        </Link>
        <nav className="flex flex-wrap items-center gap-3 text-sm">
          <select
            aria-label={t('common.language')}
            value={i18n.language}
            onChange={(e) => onLanguage(e.target.value)}
            className="rounded border border-zinc-700 bg-zinc-900 px-2 py-1"
          >
            {Object.entries(LANGUAGES).map(([code, name]) => (
              <option key={code} value={code}>
                {name}
              </option>
            ))}
          </select>
          {user ? (
            <>
              <Link to="/" className="hover:text-indigo-300">
                {t('nav.library')}
              </Link>
              <Link to="/profile" className="hover:text-indigo-300">
                {t('nav.profile')}
              </Link>
              {/* One-click logout from any page */}
              <button
                type="button"
                onClick={() => void logout()}
                className="rounded bg-zinc-800 px-3 py-1 hover:bg-zinc-700"
              >
                {t('nav.logout')}
              </button>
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

function Footer() {
  const { t } = useTranslation()
  return (
    <footer className="border-t border-zinc-800 py-4 text-center text-sm text-zinc-500">{t('footer.rights')}</footer>
  )
}

export function Layout() {
  return (
    <div className="flex min-h-screen flex-col">
      <Header />
      <main className="mx-auto w-full max-w-6xl flex-1 px-4 py-6">
        <Outlet />
      </main>
      <Footer />
    </div>
  )
}
