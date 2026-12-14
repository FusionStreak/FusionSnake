import { describe, expect, test } from 'vitest'
import { buildQuery } from './query'

describe('buildQuery', () => {
  test('builds engine and filters', () => {
    expect(
      buildQuery('standard', { source: 'official_arena', gameType: 'all', players: 'all', mergeVersions: true }),
    ).toBe('?engine=standard&source=official_arena&merge_versions=true')
  })
  test('omits all, false merge', () => {
    expect(buildQuery('standard', { source: 'all', gameType: 'all', players: 'all', mergeVersions: false })).toBe(
      '?engine=standard',
    )
  })
  test('game type and extras', () => {
    expect(
      buildQuery('a b', { source: 'custom', gameType: 'solo', players: 'all', mergeVersions: false }, { limit: '1000' }),
    ).toBe('?engine=a+b&source=custom&game_type=solo&limit=1000')
  })
  test('player count', () => {
    expect(
      buildQuery('standard', { source: 'all', gameType: 'standard', players: '2', mergeVersions: false }),
    ).toBe('?engine=standard&game_type=standard&players=2')
  })
})
