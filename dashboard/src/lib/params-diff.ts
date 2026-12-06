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

export interface ParamRow {
  path: string
  /** Value in `next`; `undefined` if `next` dropped it. */
  value: unknown
  /** Value in `prev`; `undefined` when there is no `prev` or it lacked the key. */
  before: unknown
  changed: boolean
}

/**
 * Every leaf of `prev` and `next` once, changed rows first, each group sorted by path.
 * With no `prev` (the earliest set) nothing is marked changed.
 */
export function compareParams(prev: unknown, next: unknown): ParamRow[] {
  const a = new Map<string, unknown>()
  const b = new Map<string, unknown>()
  flatten(prev, '', a)
  flatten(next, '', b)
  const hasPrev = isObj(prev)
  const rows = [...new Set([...a.keys(), ...b.keys()])].sort().map((path) => ({
    path,
    value: b.get(path),
    before: a.get(path),
    changed: hasPrev && JSON.stringify(a.get(path)) !== JSON.stringify(b.get(path)),
  }))
  return [...rows.filter((r) => r.changed), ...rows.filter((r) => !r.changed)]
}
