import { useState, type ChangeEvent, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { useAuth, userApi, type UserUpdate } from '@/entities/user'
import { ApiError } from '@/shared/api'
import { LANGUAGES } from '@/shared/i18n'
import { rules, validate, type Errors } from '@/shared/lib'
import { FormField, FormMessage, SubmitButton } from '@/shared/ui'

type Field = 'username' | 'email' | 'first_name' | 'last_name' | 'password'

/** Edit own username, email, names, preferred language and (optionally) password. */
export function ProfileForm() {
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
      setUser(await userApi.update(user.id, patch))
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
    <form onSubmit={onSubmit} noValidate className="space-y-4">
      <h2 className="text-lg font-medium">{t('editProfile.info')}</h2>
      {formError && <FormMessage kind="error">{formError}</FormMessage>}
      {saved && <FormMessage kind="success">{t('editProfile.saved')}</FormMessage>}
      <FormField label={t('auth.username')} autoComplete="username" value={values.username} error={errors.username} onChange={set('username')} />
      <FormField label={t('auth.email')} type="email" autoComplete="email" value={values.email} error={errors.email} onChange={set('email')} />
      <p className="-mt-2 text-xs text-zinc-500">{t('editProfile.private')}</p>
      <FormField label={t('auth.firstName')} autoComplete="given-name" value={values.first_name} error={errors.first_name} onChange={set('first_name')} />
      <FormField label={t('auth.lastName')} autoComplete="family-name" value={values.last_name} error={errors.last_name} onChange={set('last_name')} />
      <div className="space-y-1">
        <label htmlFor="profile-lang" className="block text-sm font-medium text-zinc-300">
          {t('editProfile.language')}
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
      <FormField label={t('editProfile.newPassword')} type="password" autoComplete="new-password" value={values.password} error={errors.password} onChange={set('password')} />
      <SubmitButton busy={busy}>{t('editProfile.save')}</SubmitButton>
    </form>
  )
}
