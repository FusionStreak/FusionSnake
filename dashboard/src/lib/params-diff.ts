export interface ParamChange {
  path: string
  before: unknown
  after: unknown
}

function isObj(v: unknown): v is Record<string, unknown> {
  return typeof v === 'object' && v !== null && !Array.isArray(v)
}

function flatten(v: unknown, prefix: string, out: Map<string, unknown>) {
  if (isObj(v)) {
    for (const [k, x] of Object.entries(v)) flatten(x, prefix ? `${prefix}.${k}` : k, out)
  } else if (prefix) {
    out.set(prefix, v)
  }
}

export function diffParams(prev: unknown, next: unknown): ParamChange[] {
  const a = new Map<string, unknown>()
  const b = new Map<string, unknown>()
  flatten(prev, '', a)
  flatten(next, '', b)
  const paths = [...new Set([...a.keys(), ...b.keys()])].sort()
  return paths
    .filter((p) => JSON.stringify(a.get(p)) !== JSON.stringify(b.get(p)))
    .map((path) => ({ path, before: a.get(path), after: b.get(path) }))
}
