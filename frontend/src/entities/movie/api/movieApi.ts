import { request } from '@/shared/api'
import type { MoviePage, MovieQuery } from '../model/types'

const PAGE_SIZE = 20

export const movieApi = {
  list: (query: MovieQuery, page: number, signal?: AbortSignal) =>
    request<MoviePage>('/movies', { query: { ...query, page, limit: PAGE_SIZE }, signal }),
  genres: (signal?: AbortSignal) => request<string[]>('/movies/genres', { signal }),
}
