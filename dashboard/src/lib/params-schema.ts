export type Field =
  | { kind: 'number'; key: string; label: string; integer: boolean; description?: string }
  | { kind: 'boolean'; key: string; label: string; description?: string }
  | { kind: 'string'; key: string; label: string; description?: string }
  | { kind: 'object'; key: string; label: string; children: Field[] }

type Json = Record<string, unknown>

function isObj(v: unknown): v is Json {
  return typeof v === 'object' && v !== null && !Array.isArray(v)
}

function schemas(openapi: unknown): Json {
  const s = isObj(openapi) && isObj(openapi.components) ? openapi.components.schemas : undefined
  return isObj(s) ? s : {}
}

function resolve(all: Json, schema: unknown, depth = 0): Json {
  if (!isObj(schema) || depth > 16) return {}
  const ref = schema.$ref
  if (typeof ref === 'string') {
    const target = all[ref.replace('#/components/schemas/', '')]
    return resolve(all, target, depth + 1)
  }
  // Optional values: oneOf/anyOf [null, X] (or allOf [X]) collapse to X.
  for (const k of ['oneOf', 'anyOf', 'allOf']) {
    const alts = schema[k]
    if (Array.isArray(alts)) {
      const real = alts.map((a) => resolve(all, a, depth + 1)).filter((a) => a.type !== 'null')
      if (real.length === 1) return { ...real[0], description: real[0].description ?? schema.description }
    }
  }
  return schema
}

function typeOf(s: Json): string | undefined {
  if (Array.isArray(s.type)) return s.type.find((t) => t !== 'null') as string | undefined
  return typeof s.type === 'string' ? s.type : undefined
}

function fieldFor(all: Json, key: string, raw: unknown, depth: number): Field {
  const s = resolve(all, raw)
  const description = typeof s.description === 'string' ? s.description : undefined
  const base = { key, label: key, ...(description ? { description } : {}) }
  const t = typeOf(s)
  if (t === 'integer') return { kind: 'number', ...base, integer: true }
  if (t === 'number') return { kind: 'number', ...base, integer: false }
  if (t === 'boolean') return { kind: 'boolean', ...base }
  if ((t === 'object' || (!t && isObj(s.properties))) && isObj(s.properties) && depth < 8) {
    return { kind: 'object', key, label: key, children: fieldsOf(all, s, depth + 1) }
  }
  return { kind: 'string', ...base }
}

function fieldsOf(all: Json, schema: Json, depth: number): Field[] {
  const props = isObj(schema.properties) ? schema.properties : {}
  return Object.entries(props).map(([k, v]) => fieldFor(all, k, v, depth))
}

export function fieldsFromSchema(openapi: unknown, schemaName: string): Field[] {
  const all = schemas(openapi)
  if (!(schemaName in all)) return []
  return fieldsOf(all, resolve(all, all[schemaName]), 0)
}

/** The schema whose top-level property set equals the keys of the current params. */
export function paramsSchemaName(openapi: unknown, current: Record<string, unknown>): string | null {
  const want = Object.keys(current).sort().join('\0')
  for (const [name, s] of Object.entries(schemas(openapi))) {
    if (!isObj(s) || !isObj(s.properties)) continue
    if (Object.keys(s.properties).sort().join('\0') === want) return name
  }
  return null
}
