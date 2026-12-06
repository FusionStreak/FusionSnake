export type Route =
  | { name: 'overview'; query: URLSearchParams }
  | { name: 'params'; engine: string; query: URLSearchParams }
  | { name: 'not-found'; query: URLSearchParams }

/** Parse a location hash like `#/params/standard?hash=abc`. */
export function parseHash(hash: string): Route {
  const raw = hash.replace(/^#/, '')
  const qi = raw.indexOf('?')
  const path = qi === -1 ? raw : raw.slice(0, qi)
  const query = new URLSearchParams(qi === -1 ? '' : raw.slice(qi + 1))
  if (path === '' || path === '/') return { name: 'overview', query }
  const m = /^\/params\/([^/]+)\/?$/.exec(path)
  if (m) return { name: 'params', engine: decodeURIComponent(m[1]), query }
  return { name: 'not-found', query }
}
