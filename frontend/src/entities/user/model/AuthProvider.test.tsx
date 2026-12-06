import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { request } from '@/shared/api'
import { json, mockApi, noContent } from '@/test/api'
import { AuthProvider } from './AuthProvider'
import { useAuth } from './context'

const ada = { id: 1, username: 'ada', language: 'en' }

function Probe() {
  const { user, loading, login, logout } = useAuth()
  return (
    <div>
      <p>{loading ? 'checking' : user ? `hello ${user.username}` : 'anonymous'}</p>
      <button onClick={() => void login({ username: 'ada', password: 'Secret123' })}>login</button>
      <button onClick={() => void logout()}>logout</button>
      <button onClick={() => void request('/movies').catch(() => undefined)}>protected call</button>
    </div>
  )
}

const renderProvider = () =>
  render(
    <QueryClientProvider client={new QueryClient()}>
      <AuthProvider>
        <Probe />
      </AuthProvider>
    </QueryClientProvider>,
  )

describe('AuthProvider', () => {
  it('starts logged out when the server answers 401 to the session check', async () => {
    mockApi({ 'GET /users/me': () => json({ code: 'unauthorized', message: 'no' }, 401) })
    renderProvider()
    expect(screen.getByText('checking')).toBeInTheDocument()
    expect(await screen.findByText('anonymous')).toBeInTheDocument()
  })

  it('restores the user from an existing session cookie', async () => {
    mockApi({ 'GET /users/me': () => json(ada) })
    renderProvider()
    expect(await screen.findByText('hello ada')).toBeInTheDocument()
  })

  it('logs in and then logs out, calling the server both times', async () => {
    const fetchMock = mockApi({
      'GET /users/me': () => json({ code: 'unauthorized', message: 'no' }, 401),
      'POST /auth/login': () => json(ada),
      'POST /auth/logout': noContent,
    })
    const user = userEvent.setup()
    renderProvider()
    await screen.findByText('anonymous')

    await user.click(screen.getByText('login'))
    expect(await screen.findByText('hello ada')).toBeInTheDocument()

    await user.click(screen.getByText('logout'))
    expect(await screen.findByText('anonymous')).toBeInTheDocument()
    expect(fetchMock).toHaveBeenCalledWith('/api/auth/logout', expect.objectContaining({ method: 'POST' }))
  })

  it('logs out locally even if the logout request fails', async () => {
    mockApi({
      'GET /users/me': () => json(ada),
      'POST /auth/logout': () => json({ code: 'server_error', message: 'boom' }, 500),
    })
    const user = userEvent.setup()
    renderProvider()
    await screen.findByText('hello ada')
    await user.click(screen.getByText('logout'))
    expect(await screen.findByText('anonymous')).toBeInTheDocument()
  })

  it('drops the user when any protected call reports an expired session (401)', async () => {
    mockApi({
      'GET /users/me': () => json(ada),
      'GET /movies': () => json({ code: 'unauthorized', message: 'expired' }, 401),
    })
    const user = userEvent.setup()
    renderProvider()
    await screen.findByText('hello ada')
    await user.click(screen.getByText('protected call'))
    expect(await screen.findByText('anonymous')).toBeInTheDocument()
  })
})
