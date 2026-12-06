import { useInfiniteQuery, useQuery } from '@tanstack/react-query'
import { movieApi } from '../api/movieApi'
import type { MovieQuery } from './types'

export const movieKeys = {
  list: (query: MovieQuery) => ['movies', query] as const,
  genres: ['genres'] as const,
}

/** Paginated movie list; `fetchNextPage` loads the following page while the server reports `has_more`. */
export function useInfiniteMovies(query: MovieQuery) {
  return useInfiniteQuery({
    queryKey: movieKeys.list(query),
    queryFn: ({ pageParam, signal }) => movieApi.list(query, pageParam, signal),
    initialPageParam: 1,
    getNextPageParam: (last) => (last.has_more ? last.page + 1 : undefined),
  })
}

export function useGenres() {
  return useQuery({ queryKey: movieKeys.genres, queryFn: ({ signal }) => movieApi.genres(signal), staleTime: Infinity })
}
