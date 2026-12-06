import { useEffect, useRef } from 'react'

interface Options {
  /** Observe only while there is something left to load and no request is in flight. */
  enabled: boolean
  onReach: () => void
  /** Start loading before the sentinel is actually visible. */
  rootMargin?: string
}

/**
 * Infinite scroll without a "next page" link: attach the returned ref to an element placed
 * after the list; `onReach` fires when it comes near the viewport. Re-enabling re-creates the
 * observer, which fires again if the sentinel is still on screen after a page loads.
 */
export function useInfiniteScrollSentinel<T extends HTMLElement>({ enabled, onReach, rootMargin = '400px' }: Options) {
  const ref = useRef<T>(null)
  const callback = useRef(onReach)
  useEffect(() => {
    callback.current = onReach
  })

  useEffect(() => {
    const el = ref.current
    if (!el || !enabled) return
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries[0].isIntersecting) callback.current()
      },
      { rootMargin },
    )
    observer.observe(el)
    return () => observer.disconnect()
  }, [enabled, rootMargin])

  return ref
}
