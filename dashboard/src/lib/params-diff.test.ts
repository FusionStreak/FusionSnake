import { describe, expect, test } from 'vitest'
import { compareParams, diffParams } from './params-diff'

describe('diffParams', () => {
  test('lists changed leaves only', () => {
    expect(diffParams({ a: 1, n: { b: true } }, { a: 2, n: { b: true } })).toEqual([
      { path: 'a', before: 1, after: 2 },
    ])
  })
  test('flattens nested paths sorted', () => {
    expect(diffParams({ n: { c: 1, b: 1 }, a: 1 }, { n: { c: 2, b: 2 }, a: 2 })).toEqual([
      { path: 'a', before: 1, after: 2 },
      { path: 'n.b', before: 1, after: 2 },
      { path: 'n.c', before: 1, after: 2 },
    ])
  })
  test('diff against nothing lists all leaves as added', () => {
    expect(diffParams(null, { a: 1, n: { b: true } })).toEqual([
      { path: 'a', before: undefined, after: 1 },
      { path: 'n.b', before: undefined, after: true },
    ])
  })
  test('equal arrays are unchanged', () => {
    expect(diffParams({ l: [1, 2] }, { l: [1, 2] })).toEqual([])
  })
})

describe('compareParams', () => {
  test('every leaf once, changed rows first, with the previous value', () => {
    const prev = { a: 1, b: 2, gone: 5, n: { x: 1 } }
    const next = { a: 1, b: 3, added: 4, n: { x: 2 } }
    expect(compareParams(prev, next)).toEqual([
      { path: 'added', value: 4, before: undefined, changed: true },
      { path: 'b', value: 3, before: 2, changed: true },
      { path: 'gone', value: undefined, before: 5, changed: true },
      { path: 'n.x', value: 2, before: 1, changed: true },
      { path: 'a', value: 1, before: 1, changed: false },
    ])
  })

  test('with no previous set nothing counts as changed', () => {
    expect(compareParams(null, { b: 2, a: 1 })).toEqual([
      { path: 'a', value: 1, before: undefined, changed: false },
      { path: 'b', value: 2, before: undefined, changed: false },
    ])
  })
})
