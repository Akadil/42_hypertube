import { useRef, useState, type ChangeEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { Avatar, useAuth, userApi } from '@/entities/user'
import { ApiError } from '@/shared/api'

const MAX_PICTURE_BYTES = 2 * 1024 * 1024
const PICTURE_TYPES = ['image/png', 'image/jpeg', 'image/webp']

export function PictureUpload() {
  const { t } = useTranslation()
  const { user, setUser } = useAuth()
  const input = useRef<HTMLInputElement>(null)
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  if (!user) return null

  async function onFile(e: ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0]
    e.target.value = '' // allow re-selecting the same file
    if (!file || !user) return
    setError(null)
    // Client-side checks for UX; the server re-validates type, size and content
    if (!PICTURE_TYPES.includes(file.type)) return setError(t('editProfile.pictureType'))
    if (file.size > MAX_PICTURE_BYTES) return setError(t('editProfile.pictureSize'))

    setBusy(true)
    try {
      const res = await userApi.uploadPicture(user.id, file)
      setUser({ ...user, picture_url: res.picture_url ?? null })
    } catch (err) {
      setError(
        err instanceof ApiError && err.status === 415
          ? t('editProfile.pictureType')
          : err instanceof ApiError && err.status === 413
            ? t('editProfile.pictureSize')
            : t('editProfile.pictureFailed'),
      )
    } finally {
      setBusy(false)
    }
  }

  async function onRemove() {
    if (!user) return
    setError(null)
    setBusy(true)
    try {
      await userApi.deletePicture(user.id)
      setUser({ ...user, picture_url: null })
    } catch {
      setError(t('editProfile.pictureFailed'))
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="flex flex-col items-center gap-3 sm:flex-row">
      <Avatar url={user.picture_url} name={user.username} size={112} />
      <div className="space-y-2 text-center sm:text-left">
        <h2 className="text-sm font-medium text-zinc-300">{t('editProfile.picture')}</h2>
        <input ref={input} type="file" accept={PICTURE_TYPES.join(',')} onChange={onFile} className="hidden" aria-label={t('editProfile.choosePicture')} />
        <div className="flex flex-wrap justify-center gap-2 sm:justify-start">
          <button type="button" disabled={busy} onClick={() => input.current?.click()} className="rounded-md bg-zinc-800 px-3 py-1.5 text-sm hover:bg-zinc-700 disabled:opacity-60">
            {t('editProfile.choosePicture')}
          </button>
          {user.picture_url && (
            <button type="button" disabled={busy} onClick={() => void onRemove()} className="rounded-md border border-zinc-700 px-3 py-1.5 text-sm hover:bg-zinc-800 disabled:opacity-60">
              {t('editProfile.removePicture')}
            </button>
          )}
        </div>
        <p className="text-xs text-zinc-500">{t('editProfile.pictureHelp')}</p>
        {error && (
          <p role="alert" className="text-sm text-red-400">
            {error}
          </p>
        )}
      </div>
    </div>
  )
}
