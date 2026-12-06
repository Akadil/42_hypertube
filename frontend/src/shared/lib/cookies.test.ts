import { describe, expect, it } from 'vitest'
import { readCookie } from './cookies'

describe('readCookie', () => {
  it('returns the value of a cookie', () => {
    document.cookie = 'csrf_token=abc123; Path=/'
    expect(readCookie('csrf_token')).toBe('abc123')
  })

  it('returns null when the cookie does not exist', () => {
    expect(readCookie('missing')).toBeNull()
  })

  it('does not match a cookie whose name merely ends with the requested one', () => {
    document.cookie = 'x_csrf_token=evil; Path=/'
    expect(readCookie('csrf_token')).toBeNull()
  })

  it('decodes percent-encoded values', () => {
    document.cookie = `name=${encodeURIComponent('a b&c')}; Path=/`
    expect(readCookie('name')).toBe('a b&c')
  })

  it('returns null instead of throwing on malformed encoding', () => {
    document.cookie = 'broken=%E0%A4%A; Path=/'
    expect(readCookie('broken')).toBeNull()
  })
})
