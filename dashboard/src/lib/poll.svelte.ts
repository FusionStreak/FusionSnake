/**
 * Run `fn` now and every `intervalMs`, pausing while the tab is hidden and
 * running again when it becomes visible. Returns a cleanup function.
 */
export function poll(fn: () => Promise<void>, intervalMs: number): () => void {
  let running = false
  const tick = async () => {
    if (document.hidden || running) return
    running = true
    try {
      await fn()
    } catch {
      // callers handle their own errors; keep polling
    } finally {
      running = false
    }
  }
  const onVisible = () => {
    if (!document.hidden) void tick()
  }
  void tick()
  const id = setInterval(() => void tick(), intervalMs)
  document.addEventListener('visibilitychange', onVisible)
  return () => {
    clearInterval(id)
    document.removeEventListener('visibilitychange', onVisible)
  }
}
