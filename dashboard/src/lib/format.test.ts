import { describe, expect, test } from 'vitest'
import { parseTime, arenaLink, isLowSample, percent, shortHash, signed, timeAgo } from './format'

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

describe('percent', () => {
  test('one decimal with a % sign', () => {
    expect(percent((2 / 3) * 100)).toBe('66.7%')
    expect(percent(0)).toBe('0.0%')
    expect(percent(100)).toBe('100.0%')
  })

  test('non-numbers pass through as text', () => {
    expect(percent('n/a')).toBe('n/a')
  })

})

describe('signed', () => {
  test('explicit sign', () => {
    expect(signed(1.54, 1)).toBe('+1.5')
    expect(signed(-0.3, 1)).toBe('-0.3')
    expect(signed(0, 2)).toBe('0.00')
    expect(signed(null, 1)).toBe('-')
  })
})
