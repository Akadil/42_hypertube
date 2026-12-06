import { describe, expect, it } from 'vitest'
import { safeRedirect } from './safeRedirect'

describe('safeRedirect (open-redirect protection)', () => {
  it.each(['/', '/movies/m1', '/?q=sintel&sort=year', '/profile'])('keeps the in-app path %s', (p) => {
    expect(safeRedirect(p)).toBe(p)
  })

  it.each([
    'https://evil.example',
    '//evil.example', // protocol-relative URL
    'javascript:alert(1)',
    'evil.example/path',
    '',
    undefined,
    null,
    42,
    { from: '/' },
  ])('falls back to "/" for %j', (p) => {
    expect(safeRedirect(p)).toBe('/')
  })
})
