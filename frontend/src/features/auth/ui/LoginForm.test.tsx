import { screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { json, mockApi } from '@/test/api'
import { renderApp } from '@/test/render'
import { LoginForm } from './LoginForm'

const anonymous = () => json({ code: 'unauthorized', message: 'no' }, 401)
const ada = { id: 1, username: 'ada', language: 'en' }

async function submit(username: string, password: string) {
  const user = userEvent.setup()
  await screen.findByRole('button', { name: 'Log in' })
  if (username) await user.type(screen.getByLabelText('Username'), username)
  if (password) await user.type(screen.getByLabelText('Password'), password)
  await user.click(screen.getByRole('button', { name: 'Log in' }))
}

/** The calls made to POST /auth/login. */
const loginCalls = (fetchMock: ReturnType<typeof mockApi>) =>
  fetchMock.mock.calls.filter(([url, init]) => url.endsWith('/auth/login') && init?.method === 'POST')

describe('LoginForm', () => {
  it('shows required errors and does not call the server when fields are empty', async () => {
    const fetchMock = mockApi({ 'GET /users/me': anonymous })
    renderApp(<LoginForm onSuccess={vi.fn()} />)
    await submit('', '')
    expect(screen.getAllByText('This field is required.')).toHaveLength(2)
    expect(loginCalls(fetchMock)).toHaveLength(0)
  })

  it('logs in with a trimmed username, then reports success to the page', async () => {
    const fetchMock = mockApi({ 'GET /users/me': anonymous, 'POST /auth/login': () => json(ada) })
    const onSuccess = vi.fn()
    renderApp(<LoginForm onSuccess={onSuccess} />)
    await submit('  ada  ', 'Secret123')
    await waitFor(() => expect(onSuccess).toHaveBeenCalledTimes(1))
    expect(JSON.parse(loginCalls(fetchMock)[0][1]!.body as string)).toEqual({ username: 'ada', password: 'Secret123' })
  })

  it('shows an invalid-credentials message on 401 and stays on the form', async () => {
    mockApi({ 'GET /users/me': anonymous, 'POST /auth/login': () => json({ code: 'invalid_credentials', message: 'x' }, 401) })
    const onSuccess = vi.fn()
    renderApp(<LoginForm onSuccess={onSuccess} />)
    await submit('ada', 'wrong')
    expect(await screen.findByRole('alert')).toHaveTextContent('Invalid username or password.')
    expect(onSuccess).not.toHaveBeenCalled()
  })

  it('shows a rate-limit message on 429', async () => {
    mockApi({ 'GET /users/me': anonymous, 'POST /auth/login': () => json({ code: 'too_many_requests', message: 'x' }, 429) })
    renderApp(<LoginForm onSuccess={vi.fn()} />)
    await submit('ada', 'Secret123')
    expect(await screen.findByRole('alert')).toHaveTextContent('Too many attempts')
  })

  it('shows a generic message for unexpected failures (e.g. network down)', async () => {
    mockApi({
      'GET /users/me': anonymous,
      'POST /auth/login': () => Promise.reject(new TypeError('Failed to fetch')),
    })
    renderApp(<LoginForm onSuccess={vi.fn()} />)
    await submit('ada', 'Secret123')
    expect(await screen.findByRole('alert')).toHaveTextContent('Something went wrong')
  })

  it('explains a failed Omniauth redirect', async () => {
    mockApi({ 'GET /users/me': anonymous })
    renderApp(<LoginForm onSuccess={vi.fn()} oauthFailed />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Sign-in with the provider failed')
  })
})
