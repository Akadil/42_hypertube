import { useTranslation } from 'react-i18next'
import { MovieCard, useInfiniteMovies, type MovieQuery } from '@/entities/movie'
import { useInfiniteScrollSentinel } from '@/shared/lib'

/** Thumbnail grid. Pages load on scroll: there is deliberately no "next page" link. */
export function MovieList({ query }: { query: MovieQuery }) {
  const { t } = useTranslation()
  const movies = useInfiniteMovies(query)
  const { hasNextPage, isFetchingNextPage, fetchNextPage } = movies

  const sentinel = useInfiniteScrollSentinel<HTMLDivElement>({
    enabled: hasNextPage && !isFetchingNextPage,
    onReach: () => void fetchNextPage(),
  })

  if (movies.isError) {
    return (
      <div role="alert" className="space-y-2 text-red-300">
        <p>{t('movie.error')}</p>
        <button type="button" onClick={() => void movies.refetch()} className="rounded bg-zinc-800 px-3 py-1 text-sm hover:bg-zinc-700">
          {t('movie.retry')}
        </button>
      </div>
    )
  }
  if (movies.isPending) return <p className="text-zinc-400">{t('common.loading')}</p>

  const items = movies.data.pages.flatMap((p) => p.items)
  if (items.length === 0) return <p className="text-zinc-400">{t('movie.empty')}</p>

  return (
    <>
      <ul className="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
        {items.map((m) => (
          <li key={m.id}>
            <MovieCard movie={m} />
          </li>
        ))}
      </ul>
      <div ref={sentinel} className="h-8 text-center text-sm text-zinc-500" aria-live="polite">
        {isFetchingNextPage ? t('movie.loadingMore') : !hasNextPage ? t('movie.end') : ''}
      </div>
    </>
  )
}
