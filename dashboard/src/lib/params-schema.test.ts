import { describe, expect, test } from 'vitest'
import { fieldsFromSchema, paramsSchemaName } from './params-schema'

const api = {
  components: {
    schemas: {
      P: {
        type: 'object',
        properties: { a: { type: 'integer' }, n: { $ref: '#/components/schemas/N' } },
      },
      N: { type: 'object', properties: { b: { type: 'boolean' }, c: { type: 'number' } } },
      Other: { type: 'object', properties: { z: { type: 'integer' } } },
    },
  },
}

describe('params schema', () => {
  test('resolves $ref and nested objects', () => {
    expect(fieldsFromSchema(api, 'P')).toEqual([
      { kind: 'number', key: 'a', label: 'a', integer: true },
      {
        kind: 'object',
        key: 'n',
        label: 'n',
        children: [
          { kind: 'boolean', key: 'b', label: 'b' },
          { kind: 'number', key: 'c', label: 'c', integer: false },
        ],
      },
    ])
  })

  test('keeps descriptions and falls back to string for unsupported shapes', () => {
    const doc = {
      components: {
        schemas: {
          Q: {
            properties: {
              list: { type: 'array', items: { type: 'integer' } },
              x: { type: 'number', description: 'help' },
              opt: { oneOf: [{ type: 'null' }, { type: 'integer' }] },
            },
          },
        },
      },
    }
    expect(fieldsFromSchema(doc, 'Q')).toEqual([
      { kind: 'string', key: 'list', label: 'list' },
      { kind: 'number', key: 'x', label: 'x', integer: false, description: 'help' },
      { kind: 'number', key: 'opt', label: 'opt', integer: true },
    ])
  })

  test('unknown schema gives no fields', () => {
    expect(fieldsFromSchema(api, 'Nope')).toEqual([])
  })

  test('picks schema whose keys match current params', () => {
    expect(paramsSchemaName(api, { n: {}, a: 1 })).toBe('P')
    expect(paramsSchemaName(api, { z: 1 })).toBe('Other')
    expect(paramsSchemaName(api, { q: 1 })).toBeNull()
    expect(paramsSchemaName({}, { q: 1 })).toBeNull()
  })
})
