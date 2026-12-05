import { useInfiniteQuery, useQuery } from '@tanstack/react-query'
import { useEffect, useMemo, useRef, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useSearchParams } from 'react-router-dom'
import { moviesApi, type MovieQuery, type MovieSort } from '../api/endpoints'
import { MovieCard } from '../components/MovieCard'
import { useDebounced } from '../lib/useDebounced'

const SORTS: MovieSort[] = ['name', 'popularity', 'rating', 'year', 'genre']
const inputCls =
  'rounded-md border border-zinc-700 bg-zinc-900 px-3 py-2 text-sm text-zinc-100 outline-none focus:border-indigo-500'

/** Parses a positive number from a string, otherwise undefined (ignores invalid input). */
function num(v: string | null, min: number, max: number): number | undefined {
  if (v === null || v.trim() === '') return undefined
  const n = Number(v)
  return Number.isFinite(n) && n >= min && n <= max ? n : undefined
}

export default function Library() {
  const { t } = useTranslation()
  const [params, setParams] = useSearchParams()

  // Free-text fields are kept locally and committed to the URL after a pause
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
  const sort = SORTS.includes(sortParam as MovieSort) ? (sortParam as MovieSort) : undefined
  const query: MovieQuery = useMemo(
    () => ({
      query: params.get('q')?.trim() || undefined,
      sort,
      order: params.get('order') === 'desc' ? 'desc' : params.get('order') === 'asc' ? 'asc' : undefined,
      genre: params.get('genre') || undefined,
      year_from: num(params.get('year_from'), 1888, 2100),
      year_to: num(params.get('year_to'), 1888, 2100),
      rating_min: num(params.get('rating_min'), 0, 10),
    }),
    [params, sort],
  )
  const defaultSort: MovieSort = query.query ? 'name' : 'popularity'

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

  const genres = useQuery({ queryKey: ['genres'], queryFn: moviesApi.genres, staleTime: Infinity })

  const movies = useInfiniteQuery({
    queryKey: ['movies', query],
    queryFn: ({ pageParam, signal }) => moviesApi.list(query, pageParam, signal),
    initialPageParam: 1,
    getNextPageParam: (last) => (last.has_more ? last.page + 1 : undefined),
  })

  // Infinite scroll: load the next page when the sentinel nears the viewport
  const sentinel = useRef<HTMLDivElement>(null)
  const { hasNextPage, isFetchingNextPage, fetchNextPage } = movies
  useEffect(() => {
    const el = sentinel.current
    if (!el || !hasNextPage) return
    const io = new IntersectionObserver(
      (entries) => {
        if (entries[0].isIntersecting && !isFetchingNextPage) void fetchNextPage()
      },
      { rootMargin: '400px' },
    )
    io.observe(el)
    return () => io.disconnect()
  }, [hasNextPage, isFetchingNextPage, fetchNextPage])

  const items = movies.data?.pages.flatMap((p) => p.items) ?? []
  const hasFilters = params.toString() !== ''

  function reset() {
    setText({ q: '', yf: '', yt: '' })
    setParams({}, { replace: true })
  }

  return (
    <div className="space-y-6">
      <h1 className="text-2xl font-semibold">{t('library.title')}</h1>

      <form role="search" onSubmit={(e) => e.preventDefault()} className="space-y-3">
        <input
          type="search"
          aria-label={t('library.search')}
          placeholder={t('library.search')}
          maxLength={200}
          value={text.q}
          onChange={(e) => setText({ ...text, q: e.target.value })}
          className={`${inputCls} w-full`}
        />
        <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-7">
          <label className="space-y-1 text-xs text-zinc-400">
            {t('library.sort')}
            <select value={sort ?? defaultSort} onChange={(e) => setParam('sort', e.target.value)} className={`${inputCls} w-full`}>
              {SORTS.map((s) => (
                <option key={s} value={s}>
                  {t(`library.sortOptions.${s}`)}
                </option>
              ))}
            </select>
          </label>
          <label className="space-y-1 text-xs text-zinc-400">
            {t('library.order')}
            <select value={params.get('order') ?? 'asc'} onChange={(e) => setParam('order', e.target.value)} className={`${inputCls} w-full`}>
              <option value="asc">{t('library.asc')}</option>
              <option value="desc">{t('library.desc')}</option>
            </select>
          </label>
          <label className="space-y-1 text-xs text-zinc-400">
            {t('library.genre')}
            <select value={params.get('genre') ?? ''} onChange={(e) => setParam('genre', e.target.value)} className={`${inputCls} w-full`}>
              <option value="">{t('library.allGenres')}</option>
              {genres.data?.map((g) => (
                <option key={g} value={g}>
                  {g}
                </option>
              ))}
            </select>
          </label>
          <label className="space-y-1 text-xs text-zinc-400">
            {t('library.yearFrom')}
            <input type="number" inputMode="numeric" min={1888} max={2100} value={text.yf} onChange={(e) => setText({ ...text, yf: e.target.value })} className={`${inputCls} w-full`} />
          </label>
          <label className="space-y-1 text-xs text-zinc-400">
            {t('library.yearTo')}
            <input type="number" inputMode="numeric" min={1888} max={2100} value={text.yt} onChange={(e) => setText({ ...text, yt: e.target.value })} className={`${inputCls} w-full`} />
          </label>
          <label className="space-y-1 text-xs text-zinc-400">
            {t('library.ratingMin')}
            <input type="number" min={0} max={10} step={0.5} value={params.get('rating_min') ?? ''} onChange={(e) => setParam('rating_min', e.target.value)} className={`${inputCls} w-full`} />
          </label>
          <div className="flex items-end">
            <button type="button" onClick={reset} disabled={!hasFilters} className="w-full rounded-md border border-zinc-700 px-3 py-2 text-sm hover:bg-zinc-800 disabled:opacity-40">
              {t('library.reset')}
            </button>
          </div>
        </div>
      </form>

      {movies.isError ? (
        <div role="alert" className="space-y-2 text-red-300">
          <p>{t('library.error')}</p>
          <button type="button" onClick={() => void movies.refetch()} className="rounded bg-zinc-800 px-3 py-1 text-sm hover:bg-zinc-700">
            {t('library.retry')}
          </button>
        </div>
      ) : movies.isPending ? (
        <p className="text-zinc-400">{t('common.loading')}</p>
      ) : items.length === 0 ? (
        <p className="text-zinc-400">{t('library.empty')}</p>
      ) : (
        <>
          <ul className="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
            {items.map((m) => (
              <li key={m.id}>
                <MovieCard movie={m} />
              </li>
            ))}
          </ul>
          <div ref={sentinel} className="h-8 text-center text-sm text-zinc-500" aria-live="polite">
            {isFetchingNextPage ? t('library.loadingMore') : !hasNextPage ? t('library.end') : ''}
          </div>
        </>
      )}
    </div>
  )
}
