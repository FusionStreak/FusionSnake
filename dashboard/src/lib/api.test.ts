import { afterEach, beforeEach, expect, test, vi } from 'vitest'
import { UnauthorizedError, apiGet, apiPost, clearKey, getKey, setKey } from './api'

const fetchMock = vi.fn()

beforeEach(() => {
  sessionStorage.clear()
  fetchMock.mockReset()
  vi.stubGlobal('fetch', fetchMock)
})
afterEach(() => vi.unstubAllGlobals())

const json = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } })

const headersOf = (call: number) =>
  new Headers((fetchMock.mock.calls[call][1] as RequestInit | undefined)?.headers)

test('api_client_sends_no_key_when_none_stored', async () => {
  fetchMock.mockResolvedValue(json(200, { ok: 1 }))
  await expect(apiGet('/status')).resolves.toEqual({ ok: 1 })
  expect(headersOf(0).has('X-API-Key')).toBe(false)
})

test('api client sends stored key', async () => {
  setKey('k')
  fetchMock.mockResolvedValue(json(200, {}))
  await apiGet('/status')
  expect(headersOf(0).get('X-API-Key')).toBe('k')
})

test('401 clears key and throws UnauthorizedError', async () => {
  setKey('bad')
  fetchMock.mockResolvedValue(json(401, { error: 'nope' }))
  await expect(apiGet('/status')).rejects.toBeInstanceOf(UnauthorizedError)
  expect(getKey()).toBeNull()
})

test('other errors throw with the body error field', async () => {
  fetchMock.mockResolvedValue(json(400, { error: 'bad params' }))
  await expect(apiPost('/standard/config', { a: 1 })).rejects.toThrow('bad params')
})

test('post sends JSON body', async () => {
  fetchMock.mockResolvedValue(json(200, {}))
  await apiPost('/x', { a: 1 })
  const init = fetchMock.mock.calls[0][1] as RequestInit
  expect(init.method).toBe('POST')
  expect(init.body).toBe('{"a":1}')
  expect(headersOf(0).get('Content-Type')).toBe('application/json')
})

test('clearKey removes key', () => {
  setKey('k')
  clearKey()
  expect(getKey()).toBeNull()
})
