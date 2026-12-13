import { screen } from '@testing-library/react'
import { Route, Routes, useLocation } from 'react-router-dom'
import { describe, expect, it } from 'vitest'
import { json, mockApi, pending } from '@/test/api'
import { renderApp } from '@/test/render'
import { GuestOnly, RequireAuth } from './guards'

const anonymous = () => json({ code: 'unauthorized', message: 'no' }, 401)
const loggedIn = () => json({ id: 1, username: 'ada', language: 'en' })

function LoginProbe() {
  const from = (useLocation().state as { from?: string } | null)?.from
  return <p>login page, from: {from ?? 'none'}</p>
}

const routes = (
  <Routes>
    <Route element={<GuestOnly />}>
      <Route path="/login" element={<LoginProbe />} />
    </Route>
    <Route element={<RequireAuth />}>
      <Route path="/" element={<p>library</p>} />
      <Route path="/movies/:id" element={<p>movie page</p>} />
    </Route>
  </Routes>
)

describe('RequireAuth', () => {
  it('sends anonymous visitors to /login and remembers where they were going (with the query)', async () => {
    mockApi({ 'GET /users/me': anonymous })
    renderApp(routes, { route: '/?q=sintel&sort=year' })
    expect(await screen.findByText('login page, from: /?q=sintel&sort=year')).toBeInTheDocument()
  })

  it('shows a loading state instead of redirecting while the session is being checked', () => {
    mockApi({ 'GET /users/me': pending })
    renderApp(routes, { route: '/movies/m1' })
    expect(screen.getByText('Loading…')).toBeInTheDocument()
    expect(screen.queryByText(/login page/)).not.toBeInTheDocument()
  })

  it('renders the page for a logged-in user', async () => {
    mockApi({ 'GET /users/me': loggedIn })
    renderApp(routes, { route: '/movies/m1' })
    expect(await screen.findByText('movie page')).toBeInTheDocument()
  })
})

describe('GuestOnly', () => {
  it('bounces a logged-in user away from /login to the library', async () => {
    mockApi({ 'GET /users/me': loggedIn })
    renderApp(routes, { route: '/login' })
    expect(await screen.findByText('library')).toBeInTheDocument()
  })
})
