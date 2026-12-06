import { describe, expect, test } from 'vitest'
import { dayTicks, hashColors, hashWinRates, paramsRuns, rollingWinRate } from './win-rate'

describe('rollingWinRate', () => {
  test('empty input', () => {
    expect(rollingWinRate([])).toEqual([])
  })

  test('uses the games so far while under the window', () => {
    expect(rollingWinRate([true, false, true, true], 20)).toEqual([100, 50, (2 / 3) * 100, 75])
  })

  test('drops games that leave the window', () => {
    expect(rollingWinRate([true, true, false, false, false], 2)).toEqual([100, 100, 50, 0, 0])
  })

  test('defaults to a 20 game window', () => {
    const wins = [...Array(20).fill(true), ...Array(20).fill(false)]
    const rates = rollingWinRate(wins)
    expect(rates[19]).toBe(100)
    expect(rates[20]).toBe(95)
    expect(rates[39]).toBe(0)
  })
})

const g = (hash: string | null, won: boolean, t = 0) => ({ t, won, hash })

describe('paramsRuns', () => {
  test('splits on hash change, including a reused hash', () => {
    expect(paramsRuns([g('a', true), g('a', false), g('b', true), g('a', true)])).toEqual([
      { hash: 'a', start: 0, end: 1 },
      { hash: 'b', start: 2, end: 2 },
      { hash: 'a', start: 3, end: 3 },
    ])
  })

  test('empty input', () => {
    expect(paramsRuns([])).toEqual([])
  })

  test('all legacy rows form one run', () => {
    expect(paramsRuns([g(null, true), g(null, false)])).toEqual([{ hash: null, start: 0, end: 1 }])
  })
})

describe('hashWinRates', () => {
  test('pools all runs of a hash', () => {
    const r = hashWinRates([g('a', true), g('b', false), g('a', false), g('a', true)])
    expect(r.get('a')).toEqual({ rate: (2 / 3) * 100, games: 3 })
    expect(r.get('b')).toEqual({ rate: 0, games: 1 })
  })
})

describe('hashColors', () => {
  test('cycles the series palette in first-seen order and greys legacy', () => {
    const hs = ['a', 'b', 'c', 'd', 'e', 'f', 'g'].map((h) => g(h, true))
    const c = hashColors([g(null, true), ...hs, g('a', true)])
    expect(c.get(null)).toBe('var(--muted-foreground)')
    expect(c.get('a')).toBe('var(--series-1)')
    expect(c.get('f')).toBe('var(--series-6)')
    expect(c.get('g')).toBe('var(--series-1)')
  })
})

describe('dayTicks', () => {
  const day = (d: number, m = 0) => new Date(2026, m, d).getTime()

  test('a range inside one day gives a single in-range tick at the start', () => {
    const t = new Date(2026, 0, 1, 15).getTime()
    expect(dayTicks(t, t)).toEqual([t])
    expect(dayTicks(t, t + 3_600_000)).toEqual([t])
  })

  test('one tick per midnight inside the range, never before the first game', () => {
    expect(dayTicks(new Date(2026, 0, 1, 15).getTime(), new Date(2026, 0, 3, 1).getTime())).toEqual([
      day(2),
      day(3),
    ])
    expect(dayTicks(day(1), day(2))).toEqual([day(1), day(2)])
  })

  test('long ranges are thinned to at most 8, all in range', () => {
    const minT = new Date(2026, 0, 1, 15).getTime()
    const ticks = dayTicks(minT, day(9, 1))
    expect(ticks.length).toBeLessThanOrEqual(8)
    expect(ticks.length).toBeGreaterThan(1)
    expect(ticks[0]).toBe(day(2))
    expect(ticks.every((t) => t >= minT)).toBe(true)
  })
})
