import { describe, expect, test } from 'vitest'
import { parseTime, arenaLink, isLowSample, shortHash, timeAgo } from './format'

describe('format', () => {
  test('arena link only for arena games', () => {
    expect(arenaLink('abc', 'official_arena')).toBe('https://arena.battlesnake.com/games/abc')
    expect(arenaLink('abc', 'custom')).toBeNull()
  })
  test('low sample below 20', () => {
    expect(isLowSample(19)).toBe(true)
    expect(isLowSample(20)).toBe(false)
  })
  test('shortHash', () => {
    expect(shortHash('a3f1009c00000000')).toBe('a3f1…')
    expect(shortHash(null)).toBe('unknown')
  })
  test('timeAgo', () => {
    const now = new Date('2026-01-01T12:00:00Z')
    expect(timeAgo('2026-01-01T11:59:30Z', now)).toBe('30s ago')
    expect(timeAgo('2026-01-01T11:30:00Z', now)).toBe('30m ago')
    expect(timeAgo('2026-01-01T09:00:00Z', now)).toBe('3h ago')
    expect(timeAgo('2025-12-30T12:00:00Z', now)).toBe('2d ago')
  })

  test('sqlite timestamps are read as UTC', () => {
    expect(parseTime('2026-01-02 03:04:05').toISOString()).toBe('2026-01-02T03:04:05.000Z')
    expect(parseTime('2026-01-02T03:04:05+00:00').toISOString()).toBe('2026-01-02T03:04:05.000Z')
    expect(timeAgo('2026-01-02 03:04:05', new Date('2026-01-02T03:05:05Z'))).toBe('1m ago')
  })
})
