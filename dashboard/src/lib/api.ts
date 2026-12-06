const KEY_NAME = 'fusion-snake.api-key'

export class UnauthorizedError extends Error {
  constructor() {
    super('Unauthorized')
    this.name = 'UnauthorizedError'
  }
}

export function getKey(): string | null {
  return sessionStorage.getItem(KEY_NAME)
}

export function setKey(k: string): void {
  sessionStorage.setItem(KEY_NAME, k)
}

export function clearKey(): void {
  sessionStorage.removeItem(KEY_NAME)
}

async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  const headers = new Headers()
  const key = getKey()
  if (key) headers.set('X-API-Key', key)
  const init: RequestInit = { method, headers }
  if (body !== undefined) {
    headers.set('Content-Type', 'application/json')
    init.body = JSON.stringify(body)
  }
  const res = await fetch(path, init)
  if (res.status === 401) {
    clearKey()
    throw new UnauthorizedError()
  }
  if (!res.ok) {
    let message = `Request failed (${res.status})`
    try {
      const data = await res.json()
      if (data && typeof data.error === 'string') message = data.error
    } catch {
      // non-JSON error body; keep the generic message
    }
    throw new Error(message)
  }
  const text = await res.text()
  return (text ? JSON.parse(text) : undefined) as T
}

export function apiGet<T>(path: string): Promise<T> {
  return request<T>('GET', path)
}

export function apiPost<T>(path: string, body?: unknown): Promise<T> {
  return request<T>('POST', path, body)
}
