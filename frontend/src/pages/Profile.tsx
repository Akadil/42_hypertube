import { useRef, useState, type ChangeEvent, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { ApiError } from '../api/client'
import { usersApi, type UserUpdate } from '../api/endpoints'
import { useAuth } from '../auth/context'
import { Avatar } from '../components/Avatar'
import { FormField, FormMessage, SubmitButton } from '../components/FormField'
import { LANGUAGES } from '../i18n'
import { rules, validate, type Errors } from '../lib/validation'

const MAX_PICTURE_BYTES = 2 * 1024 * 1024
const PICTURE_TYPES = ['image/png', 'image/jpeg', 'image/webp']

type Field = 'username' | 'email' | 'first_name' | 'last_name' | 'password'

function PictureSection() {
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
    if (!PICTURE_TYPES.includes(file.type)) return setError(t('profile.pictureType'))
    if (file.size > MAX_PICTURE_BYTES) return setError(t('profile.pictureSize'))

    setBusy(true)
    try {
      const res = await usersApi.uploadPicture(user.id, file)
      setUser({ ...user, picture_url: res.picture_url ?? null })
    } catch (err) {
      setError(
        err instanceof ApiError && err.status === 415
          ? t('profile.pictureType')
          : err instanceof ApiError && err.status === 413
            ? t('profile.pictureSize')
            : t('profile.pictureFailed'),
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
      await usersApi.deletePicture(user.id)
      setUser({ ...user, picture_url: null })
    } catch {
      setError(t('profile.pictureFailed'))
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="flex flex-col items-center gap-3 sm:flex-row">
      <Avatar url={user.picture_url} name={user.username} size={112} />
      <div className="space-y-2 text-center sm:text-left">
        <h2 className="text-sm font-medium text-zinc-300">{t('profile.picture')}</h2>
        <input ref={input} type="file" accept={PICTURE_TYPES.join(',')} onChange={onFile} className="hidden" aria-label={t('profile.choosePicture')} />
        <div className="flex flex-wrap justify-center gap-2 sm:justify-start">
          <button type="button" disabled={busy} onClick={() => input.current?.click()} className="rounded-md bg-zinc-800 px-3 py-1.5 text-sm hover:bg-zinc-700 disabled:opacity-60">
            {t('profile.choosePicture')}
          </button>
          {user.picture_url && (
            <button type="button" disabled={busy} onClick={() => void onRemove()} className="rounded-md border border-zinc-700 px-3 py-1.5 text-sm hover:bg-zinc-800 disabled:opacity-60">
              {t('profile.removePicture')}
            </button>
          )}
        </div>
        <p className="text-xs text-zinc-500">{t('profile.pictureHelp')}</p>
        {error && (
          <p role="alert" className="text-sm text-red-400">
            {error}
          </p>
        )}
      </div>
    </div>
  )
}

/** The signed-in user's own profile: edit email, picture, information and language. */
export default function Profile() {
  const { t } = useTranslation()
  const { user, setUser } = useAuth()

  const [values, setValues] = useState<Record<Field, string>>({
    username: user?.username ?? '',
    email: user?.email ?? '',
    first_name: user?.first_name ?? '',
    last_name: user?.last_name ?? '',
    password: '',
  })
  const [language, setLanguageValue] = useState(user?.language ?? 'en')
  const [errors, setErrors] = useState<Errors<Field>>({})
  const [formError, setFormError] = useState<string | null>(null)
  const [saved, setSaved] = useState(false)
  const [busy, setBusy] = useState(false)

  if (!user) return null
  const set = (k: Field) => (e: ChangeEvent<HTMLInputElement>) => {
    setSaved(false)
    setValues({ ...values, [k]: e.target.value })
  }

  async function onSubmit(e: FormEvent) {
    e.preventDefault()
    if (!user) return
    setFormError(null)
    setSaved(false)

    const errs = validate(
      values,
      {
        username: rules.username,
        email: rules.email,
        first_name: rules.name,
        last_name: rules.name,
        password: (v, tr) => (v ? rules.password(v, tr) : null), // optional
      },
      t,
    )
    setErrors(errs)
    if (Object.keys(errs).length) return

    // Send only what changed
    const patch: UserUpdate = {}
    const trimmed = {
      username: values.username.trim(),
      email: values.email.trim(),
      first_name: values.first_name.trim(),
      last_name: values.last_name.trim(),
    }
    for (const k of ['username', 'email', 'first_name', 'last_name'] as const) {
      if (trimmed[k] !== (user[k] ?? '')) patch[k] = trimmed[k]
    }
    if (language !== (user.language ?? 'en')) patch.language = language
    if (values.password) patch.password = values.password
    if (Object.keys(patch).length === 0) return setSaved(true)

    setBusy(true)
    try {
      setUser(await usersApi.update(user.id, patch))
      setValues((v) => ({ ...v, password: '' }))
      setSaved(true)
    } catch (err) {
      if (err instanceof ApiError && Object.keys(err.fields).length) setErrors(err.fields as Errors<Field>)
      else if (err instanceof ApiError && (err.status === 409 || err.status === 400)) setFormError(err.message)
      else setFormError(t('errors.generic'))
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="mx-auto max-w-lg space-y-6">
      <h1 className="text-2xl font-semibold">{t('profile.title')}</h1>
      <PictureSection />

      <form onSubmit={onSubmit} noValidate className="space-y-4">
        <h2 className="text-lg font-medium">{t('profile.info')}</h2>
        {formError && <FormMessage kind="error">{formError}</FormMessage>}
        {saved && <FormMessage kind="success">{t('profile.saved')}</FormMessage>}
        <FormField label={t('auth.username')} autoComplete="username" value={values.username} error={errors.username} onChange={set('username')} />
        <FormField label={t('auth.email')} type="email" autoComplete="email" value={values.email} error={errors.email} onChange={set('email')} />
        <p className="-mt-2 text-xs text-zinc-500">{t('profile.private')}</p>
        <FormField label={t('auth.firstName')} autoComplete="given-name" value={values.first_name} error={errors.first_name} onChange={set('first_name')} />
        <FormField label={t('auth.lastName')} autoComplete="family-name" value={values.last_name} error={errors.last_name} onChange={set('last_name')} />
        <div className="space-y-1">
          <label htmlFor="profile-lang" className="block text-sm font-medium text-zinc-300">
            {t('profile.language')}
          </label>
          <select
            id="profile-lang"
            value={language}
            onChange={(e) => {
              setSaved(false)
              setLanguageValue(e.target.value)
            }}
            className="w-full rounded-md border border-zinc-700 bg-zinc-900 px-3 py-2 text-zinc-100"
          >
            {Object.entries(LANGUAGES).map(([code, name]) => (
              <option key={code} value={code}>
                {name}
              </option>
            ))}
          </select>
        </div>
        <FormField label={t('profile.newPassword')} type="password" autoComplete="new-password" value={values.password} error={errors.password} onChange={set('password')} />
        <SubmitButton busy={busy}>{t('profile.save')}</SubmitButton>
      </form>
    </div>
  )
}
