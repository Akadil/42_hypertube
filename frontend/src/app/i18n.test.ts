import { describe, expect, it } from 'vitest'
import { locales as movie } from '@/entities/movie'
import { locales as user } from '@/entities/user'
import { locales as auth } from '@/features/auth'
import { locales as editProfile } from '@/features/edit-profile'
import { locales as movieSearch } from '@/features/movie-search'
import { mergeLocales, sharedLocales } from '@/shared/i18n'
import { locales as layout } from './layout/locales'

const all = [sharedLocales, layout, auth, editProfile, movieSearch, movie, user]

/** "auth.loginTitle", "movieSearch.sortOptions.name", … */
const flatten = (tree: Record<string, unknown>, prefix = ''): string[] =>
  Object.entries(tree).flatMap(([k, v]) =>
    typeof v === 'object' && v !== null ? flatten(v as Record<string, unknown>, `${prefix}${k}.`) : [`${prefix}${k}`],
  )

describe('translations', () => {
  it('can be merged: no two slices share a namespace', () => {
    expect(() => mergeLocales(...all)).not.toThrow()
  })

  it('English and French define exactly the same keys', () => {
    const merged = mergeLocales(...all)
    expect(flatten(merged.fr).sort()).toEqual(flatten(merged.en).sort())
  })

  it.each(all.map((l, i) => [i, l] as const))('slice %i has no empty strings', (_, l) => {
    for (const lang of ['en', 'fr'] as const) {
      const values = JSON.stringify(l[lang]).match(/"[^"]*"/g) ?? []
      expect(values).not.toContain('""')
    }
  })
})
