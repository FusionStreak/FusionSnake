import type { Field } from './params-schema'

type Json = Record<string, unknown>

export type ImportResult = { ok: true; values: Json } | { ok: false; error: string }

function isObj(v: unknown): v is Json {
  return typeof v === 'object' && v !== null && !Array.isArray(v)
}

/** Check `value` against `field`; push a message per problem. */
function check(field: Field, value: unknown, path: string, problems: string[]) {
  switch (field.kind) {
    case 'number':
      if (typeof value !== 'number' || !Number.isFinite(value)) problems.push(`${path} must be a number`)
      else if (field.integer && !Number.isInteger(value)) problems.push(`${path} must be a whole number`)
      return
    case 'boolean':
      if (typeof value !== 'boolean') problems.push(`${path} must be true or false`)
      return
    case 'object':
      if (!isObj(value)) problems.push(`${path} must be an object`)
      else checkObject(field.children, value, `${path}.`, problems)
      return
    case 'string':
      // Fallback for shapes the form can't model: accept any JSON and let the server validate.
      return
  }
}

function checkObject(fields: Field[], obj: Json, prefix: string, problems: string[]) {
  const byKey = new Map(fields.map((f) => [f.key, f]))
  for (const [key, value] of Object.entries(obj)) {
    const field = byKey.get(key)
    if (!field) problems.push(`unknown key ${prefix}${key}`)
    else check(field, value, `${prefix}${key}`, problems)
  }
}

/**
 * Deep-merge `patch` over `base` without mutating either; keys missing from `patch`
 * keep `base`'s values (e.g. params added after a recorded set was saved).
 */
export function mergeParams(base: Json, patch: Json): Json {
  return merge(base, patch)
}

function merge(base: Json, patch: Json): Json {
  const out: Json = { ...base }
  for (const [k, v] of Object.entries(patch)) {
    out[k] = isObj(v) && isObj(base[k]) ? merge(base[k], v) : v
  }
  return out
}

/**
 * Parse pasted params JSON (e.g. a tuning run's `best.json`), check it against the
 * engine's schema fields, and merge it over `working`. Keys missing from the paste keep
 * their current values. Range checks are left to the server's validation on save.
 */
export function importParams(text: string, fields: Field[], working: Json): ImportResult {
  if (!text.trim()) return { ok: false, error: 'Paste a params JSON object first.' }
  let parsed: unknown
  try {
    parsed = JSON.parse(text)
  } catch (err) {
    return { ok: false, error: `That is not valid JSON: ${err instanceof Error ? err.message : String(err)}` }
  }
  if (!isObj(parsed)) return { ok: false, error: 'Expected a JSON object of params.' }
  const problems: string[] = []
  checkObject(fields, parsed, '', problems)
  if (problems.length > 0) return { ok: false, error: problems.join('; ') }
  // A JSON round trip, not structuredClone: `working` is usually a Svelte $state proxy,
  // which structuredClone rejects. Params are plain JSON, so nothing is lost.
  const base = JSON.parse(JSON.stringify(working)) as Json
  return { ok: true, values: merge(base, parsed) }
}
