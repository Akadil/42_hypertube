import { useTranslation } from 'react-i18next'
import { MOVIE_SORTS, useGenres } from '@/entities/movie'
import type { MovieFilters as Filters } from '../model/useMovieFilters'

const inputCls =
  'rounded-md border border-zinc-700 bg-zinc-900 px-3 py-2 text-sm text-zinc-100 outline-none focus:border-indigo-500'

export function MovieFilters({ filters }: { filters: Filters }) {
  const { t } = useTranslation()
  const genres = useGenres()
  const { text, setText, setParam } = filters

  return (
    <form role="search" onSubmit={(e) => e.preventDefault()} className="space-y-3">
      <input
        type="search"
        aria-label={t('movieSearch.search')}
        placeholder={t('movieSearch.search')}
        maxLength={200}
        value={text.q}
        onChange={(e) => setText({ ...text, q: e.target.value })}
        className={`${inputCls} w-full`}
      />
      <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-7">
        <label className="space-y-1 text-xs text-zinc-400">
          {t('movieSearch.sort')}
          <select value={filters.sort} onChange={(e) => setParam('sort', e.target.value)} className={`${inputCls} w-full`}>
            {MOVIE_SORTS.map((s) => (
              <option key={s} value={s}>
                {t(`movieSearch.sortOptions.${s}`)}
              </option>
            ))}
          </select>
        </label>
        <label className="space-y-1 text-xs text-zinc-400">
          {t('movieSearch.order')}
          <select value={filters.order} onChange={(e) => setParam('order', e.target.value)} className={`${inputCls} w-full`}>
            <option value="asc">{t('movieSearch.asc')}</option>
            <option value="desc">{t('movieSearch.desc')}</option>
          </select>
        </label>
        <label className="space-y-1 text-xs text-zinc-400">
          {t('movieSearch.genre')}
          <select value={filters.genre} onChange={(e) => setParam('genre', e.target.value)} className={`${inputCls} w-full`}>
            <option value="">{t('movieSearch.allGenres')}</option>
            {genres.data?.map((g) => (
              <option key={g} value={g}>
                {g}
              </option>
            ))}
          </select>
        </label>
        <label className="space-y-1 text-xs text-zinc-400">
          {t('movieSearch.yearFrom')}
          <input type="number" inputMode="numeric" min={1888} max={2100} value={text.yf} onChange={(e) => setText({ ...text, yf: e.target.value })} className={`${inputCls} w-full`} />
        </label>
        <label className="space-y-1 text-xs text-zinc-400">
          {t('movieSearch.yearTo')}
          <input type="number" inputMode="numeric" min={1888} max={2100} value={text.yt} onChange={(e) => setText({ ...text, yt: e.target.value })} className={`${inputCls} w-full`} />
        </label>
        <label className="space-y-1 text-xs text-zinc-400">
          {t('movieSearch.ratingMin')}
          <input type="number" min={0} max={10} step={0.5} value={filters.ratingMin} onChange={(e) => setParam('rating_min', e.target.value)} className={`${inputCls} w-full`} />
        </label>
        <div className="flex items-end">
          <button type="button" onClick={filters.reset} disabled={!filters.hasFilters} className="w-full rounded-md border border-zinc-700 px-3 py-2 text-sm hover:bg-zinc-800 disabled:opacity-40">
            {t('movieSearch.reset')}
          </button>
        </div>
      </div>
    </form>
  )
}
