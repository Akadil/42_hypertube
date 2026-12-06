// Client-side validation for UX only — the backend remains the source of truth.

export type Translate = (key: string) => string

const EMAIL_RE = /^[^\s@]+@[^\s@]+\.[^\s@]+$/
const USERNAME_RE = /^[A-Za-z0-9_.-]{3,32}$/

export const rules = {
  required: (v: string, t: Translate) => (v.trim() ? null : t('validation.required')),
  email: (v: string, t: Translate) =>
    !v.trim() ? t('validation.required') : EMAIL_RE.test(v) && v.length <= 254 ? null : t('validation.email'),
  username: (v: string, t: Translate) =>
    !v.trim() ? t('validation.required') : USERNAME_RE.test(v) ? null : t('validation.username'),
  name: (v: string, t: Translate) =>
    !v.trim() ? t('validation.required') : v.length > 64 ? t('validation.tooLong') : null,
  password: (v: string, t: Translate) =>
    !v
      ? t('validation.required')
      : v.length >= 8 && /[a-z]/.test(v) && /[A-Z]/.test(v) && /\d/.test(v)
        ? null
        : t('validation.password'),
}

export type Errors<K extends string> = Partial<Record<K, string>>

/** Runs each rule on the matching value and returns only the failures. */
export function validate<K extends string>(
  values: Record<K, string>,
  checks: Record<K, (v: string, t: Translate) => string | null>,
  t: Translate,
): Errors<K> {
  const errors: Errors<K> = {}
  for (const key of Object.keys(checks) as K[]) {
    const msg = checks[key](values[key], t)
    if (msg) errors[key] = msg
  }
  return errors
}
