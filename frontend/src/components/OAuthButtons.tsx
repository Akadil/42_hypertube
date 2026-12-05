import { useTranslation } from 'react-i18next'
import { oauthUrl } from '../api/endpoints'

const OAUTH_PROVIDERS = [
  { id: '42', label: '42' },
  { id: 'github', label: 'GitHub' },
] as const

export function OAuthButtons() {
  const { t } = useTranslation()
  return (
    <div className="space-y-2">
      <p className="text-center text-sm text-zinc-500">{t('common.or')}</p>
      {OAUTH_PROVIDERS.map((p) => (
        // Full-page navigation: the backend redirects to the provider
        <a
          key={p.id}
          href={oauthUrl(p.id)}
          className="block rounded-md border border-zinc-700 px-4 py-2 text-center hover:bg-zinc-800"
        >
          {t('auth.continueWith', { provider: p.label })}
        </a>
      ))}
    </div>
  )
}
