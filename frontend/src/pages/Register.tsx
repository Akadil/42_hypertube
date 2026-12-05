import { useState, type FormEvent } from 'react'
import { useTranslation } from 'react-i18next'
import { Link, useNavigate } from 'react-router-dom'
import { ApiError } from '../api/client'
import { authApi } from '../api/endpoints'
import { useAuth } from '../auth/context'
import { OAuthButtons } from '../components/OAuthButtons'
import { FormField, FormMessage, SubmitButton } from '../components/FormField'
import { rules, validate, type Errors } from '../lib/validation'

type Field = 'email' | 'username' | 'first_name' | 'last_name' | 'password'

export default function Register() {
  const { t, i18n } = useTranslation()
  const { login } = useAuth()
  const navigate = useNavigate()

  const [values, setValues] = useState<Record<Field, string>>({
    email: '',
    username: '',
    first_name: '',
    last_name: '',
    password: '',
  })
  const [errors, setErrors] = useState<Errors<Field>>({})
  const [formError, setFormError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  const set = (k: Field) => (e: React.ChangeEvent<HTMLInputElement>) => setValues({ ...values, [k]: e.target.value })

  async function onSubmit(e: FormEvent) {
    e.preventDefault()
    setFormError(null)
    const errs = validate(
      values,
      {
        email: rules.email,
        username: rules.username,
        first_name: rules.name,
        last_name: rules.name,
        password: rules.password,
      },
      t,
    )
    setErrors(errs)
    if (Object.keys(errs).length) return

    setBusy(true)
    try {
      await authApi.register({
        ...values,
        email: values.email.trim(),
        username: values.username.trim(),
        first_name: values.first_name.trim(),
        last_name: values.last_name.trim(),
        language: i18n.language,
      })
      await login(values.username.trim(), values.password)
      navigate('/', { replace: true })
    } catch (err) {
      if (err instanceof ApiError && Object.keys(err.fields).length) {
        setErrors(err.fields as Errors<Field>) // server-side field errors (422)
      } else if (err instanceof ApiError && err.status === 409) {
        setFormError(err.message)
      } else {
        setFormError(t('errors.generic'))
      }
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="mx-auto max-w-sm space-y-4">
      <h1 className="text-2xl font-semibold">{t('auth.registerTitle')}</h1>
      <form onSubmit={onSubmit} noValidate className="space-y-4">
        {formError && <FormMessage kind="error">{formError}</FormMessage>}
        <FormField label={t('auth.email')} type="email" autoComplete="email" value={values.email} error={errors.email} onChange={set('email')} />
        <FormField label={t('auth.username')} autoComplete="username" value={values.username} error={errors.username} onChange={set('username')} />
        <FormField label={t('auth.firstName')} autoComplete="given-name" value={values.first_name} error={errors.first_name} onChange={set('first_name')} />
        <FormField label={t('auth.lastName')} autoComplete="family-name" value={values.last_name} error={errors.last_name} onChange={set('last_name')} />
        <FormField label={t('auth.password')} type="password" autoComplete="new-password" value={values.password} error={errors.password} onChange={set('password')} />
        <SubmitButton busy={busy}>{t('nav.register')}</SubmitButton>
      </form>
      <OAuthButtons />
      <p className="text-sm text-zinc-400">
        {t('auth.haveAccount')}{' '}
        <Link to="/login" className="text-indigo-400 hover:underline">
          {t('nav.login')}
        </Link>
      </p>
    </div>
  )
}
