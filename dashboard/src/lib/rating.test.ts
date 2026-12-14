import { describe, expect, test } from 'vitest'
import { paramsChanges, seasonSegments } from './rating'
import type { RatingPointRecord } from './types'

const point = (season: string, hash: string | null = null): RatingPointRecord => ({
  at: '2026-01-01T00:00:00Z',
  season_id: season,
  rating: 1000,
  smoothed: 1000,
  delta: null,
  game_id: null,
  params_hash: hash,
})
const p = (season: string) => point(season)
const h = (hash: string | null) => point('s1', hash)

describe('seasonSegments', () => {
  test('empty input', () => {
    expect(seasonSegments([])).toEqual([])
  })
  test('splits at season change', () => {
    expect(seasonSegments([p('s1'), p('s1'), p('s2')]).map((s) => s.length)).toEqual([2, 1])
  })
})

describe('paramsChanges', () => {
  test('params changes skip nulls', () => {
    expect(paramsChanges([h('a'), h(null), h('a'), h('b')])).toEqual([3])
  })
  test('a leading null is not a change', () => {
    expect(paramsChanges([h(null), h('a'), h('a')])).toEqual([])
  })
})
