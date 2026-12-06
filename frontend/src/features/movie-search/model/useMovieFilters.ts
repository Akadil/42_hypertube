import { useEffect, useMemo, useState } from 'react'
import { useSearchParams } from 'react-router-dom'
import { MOVIE_SORTS, type MovieQuery, type MovieSort } from '@/entities/movie'
import { useDebounced } from '@/shared/lib'

/** Parses a number from a URL param, ignoring invalid or out-of-range input. */
function num(v: string | null, min: number, max: number): number | undefined {
  if (v === null || v.trim() === '') return undefined
  const n = Number(v)
  return Number.isFinite(n) && n >= min && n <= max ? n : undefined
}

/**
 * Search / sort / filter state. The URL is the source of truth (shareable, survives reload);
 * free-text fields are kept locally and committed to the URL after a pause.
 */
export function useMovieFilters() {
  const [params, setParams] = useSearchParams()

  const [text, setText] = useState({
    q: params.get('q') ?? '',
    yf: params.get('year_from') ?? '',
    yt: params.get('year_to') ?? '',
  })
  const debounced = useDebounced(text)

  useEffect(() => {
    setParams(
      (prev) => {
        const next = new URLSearchParams(prev)
        const set = (k: string, v: string) => (v.trim() ? next.set(k, v.trim()) : next.delete(k))
        set('q', debounced.q)
        set('year_from', debounced.yf)
        set('year_to', debounced.yt)
        return next.toString() === prev.toString() ? prev : next
      },
      { replace: true },
    )
  }, [debounced, setParams])

  const sortParam = params.get('sort')
  const sort = MOVIE_SORTS.includes(sortParam as MovieSort) ? (sortParam as MovieSort) : undefined
  const orderParam = params.get('order')

  const query: MovieQuery = useMemo(
    () => ({
      query: params.get('q')?.trim() || undefined,
      sort,
      order: orderParam === 'desc' ? 'desc' : orderParam === 'asc' ? 'asc' : undefined,
      genre: params.get('genre') || undefined,
      year_from: num(params.get('year_from'), 1888, 2100),
      year_to: num(params.get('year_to'), 1888, 2100),
      rating_min: num(params.get('rating_min'), 0, 10),
    }),
    [params, sort, orderParam],
  )

  const setParam = (key: string, value: string) =>
    setParams(
      (prev) => {
        const next = new URLSearchParams(prev)
        if (value) next.set(key, value)
        else next.delete(key)
        return next
      },
      { replace: true },
    )

  function reset() {
    setText({ q: '', yf: '', yt: '' })
    setParams({}, { replace: true })
  }

  return {
    /** Parsed, validated query for the API. */
    query,
    text,
    setText,
    /** Displayed sort: the explicit choice, else the server default (name when searching, popularity otherwise). */
    sort: sort ?? (query.query ? 'name' : 'popularity'),
    order: orderParam === 'desc' ? 'desc' : 'asc',
    genre: params.get('genre') ?? '',
    ratingMin: params.get('rating_min') ?? '',
    setParam,
    reset,
    hasFilters: params.toString() !== '',
  } as const
}

export type MovieFilters = ReturnType<typeof useMovieFilters>
