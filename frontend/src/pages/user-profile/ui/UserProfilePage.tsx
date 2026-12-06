import { useTranslation } from 'react-i18next'
import { useParams } from 'react-router-dom'
import { ApiError } from '@/shared/api'
import { Avatar, useUser } from '@/entities/user'

/** Public profile of any user: picture + information. The email is never shown. */
export function UserProfilePage() {
  const { t } = useTranslation()
  const { id } = useParams()
  const userId = /^\d+$/.test(id ?? '') ? Number(id) : null
  const user = useUser(userId)

  if (userId === null || (user.error instanceof ApiError && user.error.status === 404)) {
    return <p className="text-zinc-400">{t('user.notFound')}</p>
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
