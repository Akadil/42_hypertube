import { describe, expect, it } from 'vitest'
import { rules, validate } from './validation'

const t = (key: string) => key // keys are enough to identify the failing rule

describe('rules.email', () => {
  it.each(['a@b.co', 'first.last+tag@example.org'])('accepts %s', (v) => {
    expect(rules.email(v, t)).toBeNull()
  })
  it.each(['', '   ', 'plain', 'a@b', '@b.co', 'a b@c.de'])('rejects %j', (v) => {
    expect(rules.email(v, t)).not.toBeNull()
  })
  it('rejects addresses over 254 characters', () => {
    expect(rules.email(`${'a'.repeat(250)}@b.co`, t)).toBe('validation.email')
  })
})

describe('rules.username', () => {
  it.each(['abc', 'user_name-1.x'])('accepts %s', (v) => expect(rules.username(v, t)).toBeNull())
  it.each(['ab', 'a'.repeat(33), 'has space', '<script>'])('rejects %j', (v) => {
    expect(rules.username(v, t)).toBe('validation.username')
  })
})

describe('rules.password', () => {
  it('accepts a strong password', () => expect(rules.password('Abcdef12', t)).toBeNull())
  it.each(['short1A', 'alllowercase1', 'ALLUPPERCASE1', 'NoDigitsHere'])('rejects %s', (v) => {
    expect(rules.password(v, t)).toBe('validation.password')
  })
  it('reports an empty password as required', () => expect(rules.password('', t)).toBe('validation.required'))
})

describe('rules.name', () => {
  it('requires a value and caps the length', () => {
    expect(rules.name(' ', t)).toBe('validation.required')
    expect(rules.name('x'.repeat(65), t)).toBe('validation.tooLong')
    expect(rules.name('Ada', t)).toBeNull()
  })
})

describe('validate', () => {
  it('returns only the failing fields', () => {
    const errors = validate(
      { email: 'nope', username: 'valid_name' },
      { email: rules.email, username: rules.username },
      t,
    )
    expect(errors).toEqual({ email: 'validation.email' })
  })
  it('returns an empty object when everything is valid', () => {
    expect(validate({ username: 'valid_name' }, { username: rules.username }, t)).toEqual({})
  })
})
