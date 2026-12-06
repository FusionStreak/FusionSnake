import { expect, test } from 'vitest'
import { parseHash } from './router'

test('empty and root hashes are overview', () => {
  expect(parseHash('').name).toBe('overview')
  expect(parseHash('#/').name).toBe('overview')
})
test('params route with query', () => {
  const r = parseHash('#/params/standard?hash=abc')
  expect(r.name).toBe('params')
  if (r.name === 'params') expect(r.engine).toBe('standard')
  expect(r.query.get('hash')).toBe('abc')
})
test('unknown route', () => {
  expect(parseHash('#/nope').name).toBe('not-found')
})
