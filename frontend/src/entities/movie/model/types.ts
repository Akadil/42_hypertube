import type { Schemas } from '@/shared/api'

export type MovieSummary = Schemas['MovieSummary']
export type MoviePage = Schemas['MoviePage']

export const MOVIE_SORTS = ['name', 'popularity', 'rating', 'year', 'genre'] as const
export type MovieSort = (typeof MOVIE_SORTS)[number]

export interface MovieQuery {
  query?: string
  sort?: MovieSort
  order?: 'asc' | 'desc'
  genre?: string
  year_from?: number
  year_to?: number
  rating_min?: number
}
