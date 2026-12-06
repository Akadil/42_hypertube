import { describe, expect, it } from 'vitest'
import { mergeLocales, type Locales } from './index'

const bundle = (ns: string): Locales => ({ en: { [ns]: { hello: 'Hello' } }, fr: { [ns]: { hello: 'Bonjour' } } })

describe('mergeLocales', () => {
  it('combines the namespaces of every slice, per language', () => {
    const merged = mergeLocales(bundle('auth'), bundle('movie'))
    expect(Object.keys(merged.en)).toEqual(['auth', 'movie'])
    expect(merged.fr).toEqual({ auth: { hello: 'Bonjour' }, movie: { hello: 'Bonjour' } })
  })

  it('fails fast when two slices define the same namespace', () => {
    expect(() => mergeLocales(bundle('auth'), bundle('auth'))).toThrow(/Duplicate i18n namespace "auth"/)
  })
})
