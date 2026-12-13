// Public API of the `movie` entity — import from '@/entities/movie', never from inner files.
export { movieApi } from './api/movieApi'
export { useGenres, useInfiniteMovies } from './model/queries'
export { MOVIE_SORTS, type MovieQuery, type MoviePage, type MovieSort, type MovieSummary } from './model/types'
export { MovieCard } from './ui/MovieCard'
export { locales } from './locales'
