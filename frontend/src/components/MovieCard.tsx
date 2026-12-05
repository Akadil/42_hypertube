import { useTranslation } from 'react-i18next'
import { Link } from 'react-router-dom'
import type { MovieSummary } from '../api/endpoints'

export function MovieCard({ movie }: { movie: MovieSummary }) {
  const { t } = useTranslation()
  const watched = movie.watched === true

  return (
    <Link
      to={`/movies/${encodeURIComponent(movie.id)}`}
      className="group block overflow-hidden rounded-lg border border-zinc-800 bg-zinc-900 focus-visible:outline-2 focus-visible:outline-indigo-400"
    >
      <div className="relative aspect-[2/3] bg-zinc-800">
        {movie.cover_url ? (
          <img
            src={movie.cover_url}
            alt=""
            loading="lazy"
            className={`h-full w-full object-cover transition ${watched ? 'opacity-50 group-hover:opacity-80' : ''}`}
          />
        ) : (
          <div className="flex h-full items-center justify-center text-sm text-zinc-500">{t('library.noCover')}</div>
        )}
        <span
          className={`absolute right-2 top-2 rounded px-2 py-0.5 text-xs font-medium ${
            watched ? 'bg-green-700 text-white' : 'bg-indigo-600 text-white'
          }`}
        >
          {watched ? `✓ ${t('library.watched')}` : t('library.unwatched')}
        </span>
      </div>
      <div className="space-y-1 p-3">
        <h3 className="line-clamp-2 text-sm font-semibold leading-tight">{movie.name}</h3>
        <p className="flex items-center justify-between text-xs text-zinc-400">
          <span>{movie.year ?? ''}</span>
          {movie.rating != null && <span className="text-amber-400">★ {movie.rating.toFixed(1)}</span>}
        </p>
      </div>
    </Link>
  )
}
