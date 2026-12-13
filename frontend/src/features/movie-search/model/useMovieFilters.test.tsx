import { renderHook } from '@testing-library/react'
import type { ReactNode } from 'react'
import { MemoryRouter } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import { useMovieFilters } from './useMovieFilters'

const at = (url: string) =>
  renderHook(() => useMovieFilters(), {
    wrapper: ({ children }: { children: ReactNode }) => <MemoryRouter initialEntries={[url]}>{children}</MemoryRouter>,
  }).result.current

describe('useMovieFilters', () => {
  it('builds the API query from the URL', () => {
    const f = at('/?q=%20sintel%20&sort=year&order=desc&genre=Drama&year_from=1990&year_to=2010&rating_min=7.5')
    expect(f.query).toEqual({
      query: 'sintel',
      sort: 'year',
      order: 'desc',
      genre: 'Drama',
      year_from: 1990,
      year_to: 2010,
      rating_min: 7.5,
    })
    expect(f.hasFilters).toBe(true)
  })

  it('ignores invalid or out-of-range values instead of sending them to the server', () => {
    const f = at('/?sort=bogus&order=sideways&year_from=abc&year_to=3000&rating_min=99')
    expect(f.query).toEqual({
      query: undefined,
      sort: undefined,
      order: undefined,
      genre: undefined,
      year_from: undefined,
      year_to: undefined,
      rating_min: undefined,
    })
  })

  it('defaults to popularity, or to name while searching (matches the server default)', () => {
    expect(at('/').sort).toBe('popularity')
    expect(at('/?q=sintel').sort).toBe('name')
    expect(at('/?q=sintel&sort=rating').sort).toBe('rating')
  })

  it('has no active filters on a clean URL', () => {
    expect(at('/').hasFilters).toBe(false)
  })
})
