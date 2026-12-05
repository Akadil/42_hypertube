import type { Schemas } from '../api/client'

export type MockUser = Schemas['User'] & {
  id: number
  password: string
  email: string
}

export type MockComment = Schemas['Comment'] & {
  user_id: number
}

/** Deterministic placeholder cover (inline SVG, no network). */
function cover(title: string, hue: number): string {
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" width="300" height="450">` +
    `<rect width="100%" height="100%" fill="hsl(${hue},45%,28%)"/>` +
    `<text x="150" y="225" fill="white" font-size="26" font-family="sans-serif" text-anchor="middle">` +
    `${title.replace(/[<>&"]/g, '')}</text></svg>`
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`
}

export const users: MockUser[] = [
  { id: 1, username: 'demo', password: 'Password1', email: 'demo@example.com', first_name: 'Demo', last_name: 'User', picture_url: null, language: 'en' },
  { id: 2, username: 'alice', password: 'Password1', email: 'alice@example.com', first_name: 'Alice', last_name: 'Martin', picture_url: null, language: 'fr' },
  { id: 3, username: 'bob', password: 'Password1', email: 'bob@example.com', first_name: 'Bob', last_name: 'Stone', picture_url: null, language: 'en' },
]

const GENRES = ['Drama', 'Comedy', 'Sci-Fi', 'Documentary', 'Horror', 'Animation']
const TITLES = [
  'Night of the Living Dead', 'Nosferatu', 'A Trip to the Moon', 'Metropolis', 'The Cabinet of Dr. Caligari',
  'Big Buck Bunny', 'Sintel', 'Tears of Steel', 'Elephants Dream', 'Charade', 'His Girl Friday',
  'The General', 'Sherlock Jr.', 'The Kid', 'Plan 9 from Outer Space', 'Detour', 'D.O.A.',
  'The Last Man on Earth', 'Carnival of Souls', 'The Brain That Wouldn\'t Die', 'Cosmos Laundromat',
  'Spring', 'Glass Half', 'Agent 327',
]

// Extra generated titles so infinite scroll has several pages to load
const CATALOGUE_SIZE = 120
const ADJ = ['Silent', 'Crimson', 'Lost', 'Electric', 'Hidden', 'Golden', 'Midnight', 'Frozen', 'Broken', 'Distant', 'Wild', 'Iron']
const NOUN = ['River', 'Empire', 'Garden', 'Signal', 'Harbor', 'Mirror', 'Desert', 'Orchestra', 'Lantern', 'Voyage']
const generated = ADJ.flatMap((a) => NOUN.map((n) => `The ${a} ${n}`))
const ALL_TITLES = [...TITLES, ...generated].slice(0, CATALOGUE_SIZE)

export const movies = ALL_TITLES.map((name, i): Schemas['Movie'] & { popularity: number } => ({
  id: `m${i + 1}`,
  name,
  year: 1920 + ((i * 7) % 95),
  rating: Math.round((5 + ((i * 37) % 45) / 10) * 10) / 10,
  length: 60 + ((i * 13) % 70),
  summary: `Mock summary for “${name}”. Lorem ipsum dolor sit amet, consectetur adipiscing elit.`,
  genres: [GENRES[i % GENRES.length], GENRES[(i + 2) % GENRES.length]],
  cast: [
    { name: 'Jane Producer', role: 'producer' },
    { name: 'John Director', role: 'director' },
    { name: 'Ann Actor', role: 'actor' },
  ],
  cover_url: cover(name, (i * 47) % 360),
  subtitles: [{ lang: 'en', url: `/movies/m${i + 1}/subtitles/en` }],
  comments_count: 0,
  watched: false,
  popularity: 10_000 - i * 17,
}))

export const comments: MockComment[] = [
  { id: 1, comment: 'Great classic!', username: 'alice', user_id: 2, movie_id: 'm1', date: '2026-11-01T10:00:00Z' },
  { id: 2, comment: 'Loved the soundtrack.', username: 'bob', user_id: 3, movie_id: 'm1', date: '2026-11-02T18:30:00Z' },
  { id: 3, comment: 'A bit slow but beautiful.', username: 'alice', user_id: 2, movie_id: 'm2', date: '2026-11-05T09:15:00Z' },
]

/** Per-user watched ids, keyed by user id. */
export const watched = new Map<number, Set<string>>([[1, new Set(['m1', 'm6'])]])
