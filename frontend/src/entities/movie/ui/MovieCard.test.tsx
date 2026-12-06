import { render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import type { MovieSummary } from '../model/types'
import { MovieCard } from './MovieCard'

const movie: MovieSummary = { id: 'm1', name: 'Sintel', year: 2010, rating: 7.54, cover_url: 'data:image/png;base64,AAAA', watched: false }
const renderCard = (m: Partial<MovieSummary> = {}) =>
  render(
    <MemoryRouter>
      <MovieCard movie={{ ...movie, ...m }} />
    </MemoryRouter>,
  )

describe('MovieCard', () => {
  it('shows name, year, rounded rating, and links to the movie page', () => {
    renderCard()
    expect(screen.getByText('Sintel')).toBeInTheDocument()
    expect(screen.getByText('2010')).toBeInTheDocument()
    expect(screen.getByText('★ 7.5')).toBeInTheDocument()
    expect(screen.getByRole('link')).toHaveAttribute('href', '/movies/m1')
  })

  it('distinguishes watched from unwatched movies', () => {
    const { unmount } = renderCard({ watched: true })
    expect(screen.getByText('✓ Watched')).toBeInTheDocument()
    unmount()
    renderCard({ watched: false })
    expect(screen.getByText('Not watched yet')).toBeInTheDocument()
  })

  it('hides the rating and year when unknown, and shows a placeholder without a cover', () => {
    renderCard({ rating: null, year: null, cover_url: null })
    expect(screen.queryByText(/★/)).not.toBeInTheDocument()
    expect(screen.getByText('No cover')).toBeInTheDocument()
  })

  it('encodes unusual ids in the link', () => {
    renderCard({ id: 'a/b c' })
    expect(screen.getByRole('link')).toHaveAttribute('href', '/movies/a%2Fb%20c')
  })
})
