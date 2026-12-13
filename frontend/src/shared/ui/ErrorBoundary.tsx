import { Component, type ErrorInfo, type ReactNode } from 'react'
import { useTranslation } from 'react-i18next'

function DefaultFallback({ onRetry }: { onRetry: () => void }) {
  const { t } = useTranslation()
  return (
    <div role="alert" className="mx-auto max-w-md space-y-4 p-8 text-center">
      <h1 className="text-2xl font-semibold">{t('errors.boundaryTitle')}</h1>
      <p className="text-zinc-400">{t('errors.boundaryBody')}</p>
      <div className="flex justify-center gap-3">
        <button type="button" onClick={onRetry} className="rounded-md bg-zinc-800 px-4 py-2 hover:bg-zinc-700">
          {t('errors.tryAgain')}
        </button>
        <button type="button" onClick={() => window.location.reload()} className="rounded-md bg-indigo-600 px-4 py-2 text-white hover:bg-indigo-500">
          {t('errors.reload')}
        </button>
      </div>
    </div>
  )
}

interface Props {
  children: ReactNode
  /** Custom fallback; receives a function that clears the error and re-renders the children. */
  fallback?: (retry: () => void) => ReactNode
  /** Hook for error reporting (e.g. Sentry). Defaults to console.error only. */
  onError?: (error: Error, info: ErrorInfo) => void
}

interface State {
  failed: boolean
}

/**
 * Catches render-time errors below it so a bug in one component shows a recovery screen
 * instead of a blank page. Does not catch errors in event handlers or async code
 * (those are handled where they happen).
 */
export class ErrorBoundary extends Component<Props, State> {
  state: State = { failed: false }

  static getDerivedStateFromError(): State {
    return { failed: true }
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error('Unhandled render error', error, info.componentStack)
    this.props.onError?.(error, info)
  }

  private retry = () => this.setState({ failed: false })

  render() {
    if (!this.state.failed) return this.props.children
    return this.props.fallback ? this.props.fallback(this.retry) : <DefaultFallback onRetry={this.retry} />
  }
}
