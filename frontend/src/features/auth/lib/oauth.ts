import { API_BASE_URL } from '@/shared/api'

/**
 * URL that starts an Omniauth flow. Used for a full-page navigation, not fetch:
 * the backend redirects to the provider, then back to `/` with the session cookie set
 * (or to `/login?error=oauth` on failure).
 */
export function oauthUrl(provider: string): string {
  return `${API_BASE_URL}/auth/oauth/${encodeURIComponent(provider)}`
}
