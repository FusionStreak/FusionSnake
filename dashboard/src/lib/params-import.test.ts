import { describe, expect, test } from 'vitest'
import { importParams, mergeParams } from './params-import'
import type { Field } from './params-schema'

const fields: Field[] = [
  { kind: 'number', key: 'area', label: 'area', integer: true },
  { kind: 'number', key: 'ratio', label: 'ratio', integer: false },
  { kind: 'boolean', key: 'flag', label: 'flag' },
  { kind: 'object', key: 'nested', label: 'nested', children: [{ kind: 'number', key: 'w', label: 'w', integer: true }] },
]
const working = { area: 100, ratio: 0.5, flag: false, nested: { w: 3 } }

describe('importParams', () => {
  test('full object replaces every value', () => {
    const r = importParams('{"area":120,"ratio":0.25,"flag":true,"nested":{"w":7}}', fields, working)
    expect(r).toEqual({ ok: true, values: { area: 120, ratio: 0.25, flag: true, nested: { w: 7 } } })
  })

  test('partial object updates only the keys it has and leaves the input untouched', () => {
    const r = importParams('{"area":130,"nested":{"w":9}}', fields, working)
    expect(r).toEqual({ ok: true, values: { area: 130, ratio: 0.5, flag: false, nested: { w: 9 } } })
    expect(working.area).toBe(100)
  })

  test('invalid JSON is rejected', () => {
    const r = importParams('{"area":', fields, working)
    expect(r.ok).toBe(false)
    if (!r.ok) expect(r.error).toMatch(/not valid JSON/)
  })

  test('non-object JSON is rejected', () => {
    const r = importParams('[1,2]', fields, working)
    expect(r.ok).toBe(false)
    if (!r.ok) expect(r.error).toMatch(/object/)
  })

  test('unknown keys are rejected and named, including nested ones', () => {
    const r = importParams('{"area":1,"bogus":2,"nested":{"x":1}}', fields, working)
    expect(r.ok).toBe(false)
    if (!r.ok) {
      expect(r.error).toContain('bogus')
      expect(r.error).toContain('nested.x')
    }
  })

  test('wrong types are rejected with the path', () => {
    for (const [text, path] of [
      ['{"area":"120"}', 'area'],
      ['{"area":1.5}', 'area'],
      ['{"flag":1}', 'flag'],
      ['{"nested":5}', 'nested'],
      ['{"nested":{"w":true}}', 'nested.w'],
    ] as const) {
      const r = importParams(text, fields, working)
      expect(r.ok, text).toBe(false)
      if (!r.ok) expect(r.error, text).toContain(path)
    }
  })

  test('accepts a proxied working copy (Svelte $state) without cloning it', () => {
    const proxied = new Proxy({ ...working, nested: new Proxy({ w: 3 }, {}) }, {})
    const r = importParams('{"area":140}', fields, proxied)
    expect(r).toEqual({ ok: true, values: { area: 140, ratio: 0.5, flag: false, nested: { w: 3 } } })
  })

  test('empty input is rejected', () => {
    expect(importParams('   ', fields, working).ok).toBe(false)
  })
})

describe('mergeParams', () => {
  test('keeps current values for keys the loaded set predates, including nested ones', () => {
    const current = { a: 1, added_later: 7, tier: { x: 1, y: 2 } }
    const loaded = { a: 5, tier: { x: 9 } }
    expect(mergeParams(current, loaded)).toEqual({ a: 5, added_later: 7, tier: { x: 9, y: 2 } })
    expect(current).toEqual({ a: 1, added_later: 7, tier: { x: 1, y: 2 } })
  })
})
