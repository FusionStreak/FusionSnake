import { describe, expect, test } from 'vitest'
import { rollingWinRate } from './win-rate'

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
