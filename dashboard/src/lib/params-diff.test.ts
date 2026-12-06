import { describe, expect, test } from 'vitest'
import { diffParams } from './params-diff'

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
