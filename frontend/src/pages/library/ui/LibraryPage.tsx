import { useTranslation } from 'react-i18next'
import { MovieFilters, useMovieFilters } from '@/features/movie-search'
import { MovieList } from './MovieList'

export function LibraryPage() {
  const { t } = useTranslation()
  const filters = useMovieFilters()

  return (
    <div className="space-y-6">
      <h1 className="text-2xl font-semibold">{t('nav.library')}</h1>
      <MovieFilters filters={filters} />
      <MovieList query={filters.query} />
    </div>
  )
}
