import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { App } from './App'
import './i18n'
import './styles/index.css'

async function enableMocking() {
  // Dev only, opt-in via VITE_USE_MOCKS=true: serve the API from in-memory fake data (no backend needed).
  // `import.meta.env.DEV` is a build-time constant, so the mock code is removed from production bundles.
  if (!import.meta.env.DEV || import.meta.env.VITE_USE_MOCKS !== 'true') return
  const { worker } = await import('@/mocks/browser')
  await worker.start({ onUnhandledFrame: 'bypass', quiet: true })
}

void enableMocking().then(() =>
  createRoot(document.getElementById('root')!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  ),
)
