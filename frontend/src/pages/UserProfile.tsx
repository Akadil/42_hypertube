import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { useParams } from 'react-router-dom'
import { ApiError } from '../api/client'
import { usersApi } from '../api/endpoints'
import { Avatar } from '../components/Avatar'

/** Public profile of any user: picture + information. The email is never shown. */
export default function UserProfile() {
  const { t } = useTranslation()
  const { id } = useParams()
  const userId = /^\d+$/.test(id ?? '') ? Number(id) : null

  const user = useQuery({
    queryKey: ['user', userId],
    queryFn: () => usersApi.get(userId!),
    enabled: userId !== null,
  })

  if (userId === null || (user.error instanceof ApiError && user.error.status === 404)) {
    return <p className="text-zinc-400">{t('profile.notFound')}</p>
  }
  if (user.isError) return <p role="alert" className="text-red-300">{t('errors.generic')}</p>
  if (!user.data) return <p className="text-zinc-400">{t('common.loading')}</p>

  const u = user.data
  const fullName = [u.first_name, u.last_name].filter(Boolean).join(' ')

  return (
    <section className="flex flex-col items-center gap-4 sm:flex-row sm:items-start">
      <Avatar url={u.picture_url} name={u.username} size={128} />
      <div className="text-center sm:text-left">
        <h1 className="text-2xl font-semibold">{u.username}</h1>
        {fullName && <p className="text-zinc-400">{fullName}</p>}
      </div>
    </section>
  )
}
