import '@testing-library/jest-dom/vitest'
import { cleanup } from '@testing-library/react'
import { afterEach } from 'vitest'
// Real English translations, so tests assert what users actually read
import '@/app/i18n'

afterEach(() => {
  cleanup()
  // jsdom keeps cookies/localStorage between tests in a file: reset them
  for (const c of document.cookie.split('; ')) {
    const name = c.split('=')[0]
    if (name) document.cookie = `${name}=; Max-Age=0; Path=/`
  }
  localStorage.clear()
})
