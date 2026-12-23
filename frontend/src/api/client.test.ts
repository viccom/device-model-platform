import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import {
  ApiError,
  getStoredToken,
  http,
  request,
  requestText,
  setUnauthorizedHandler,
  storeToken,
} from './client'

function mockResponse(status: number, body: unknown, headers: Record<string, string> = {}): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    headers: {
      get: (name: string) => headers[name.toLowerCase()] ?? headers[name] ?? null,
    },
    text: async () => (typeof body === 'string' ? body : JSON.stringify(body)),
  } as unknown as Response
}

describe('API client', () => {
  beforeEach(() => {
    window.localStorage.clear()
    setUnauthorizedHandler(null)
  })

  afterEach(() => {
    vi.unstubAllGlobals()
    setUnauthorizedHandler(null)
  })

  it('sends bearer auth, serializes non-empty query values and exposes ETag', async () => {
    storeToken('dmp_test_token')
    expect(getStoredToken()).toBe('dmp_test_token')
    const fetchMock = vi.fn().mockResolvedValue(mockResponse(200, { items: [] }, { etag: '"7"' }))
    vi.stubGlobal('fetch', fetchMock)

    const response = await request('GET', '/api/v1/models', {
      query: { q: 'dtz', status: undefined, offset: 0 },
    })

    expect(response.data).toEqual({ items: [] })
    expect(response.etag).toBe('"7"')
    const [url, init] = fetchMock.mock.calls[0]
    expect(url).toBe('/api/v1/models?q=dtz&offset=0')
    expect(init.headers.Authorization).toBe('Bearer dmp_test_token')
    expect(init.body).toBeUndefined()
  })

  it('sends JSON and If-Match for PATCH', async () => {
    const fetchMock = vi.fn().mockResolvedValue(mockResponse(200, { vendor_id: 'acme' }))
    vi.stubGlobal('fetch', fetchMock)

    await http.patch('/api/v1/vendors/acme', { name: 'ACME' }, '"4"')

    const [, init] = fetchMock.mock.calls[0]
    expect(init.method).toBe('PATCH')
    expect(init.headers['Content-Type']).toBe('application/json')
    expect(init.headers['If-Match']).toBe('"4"')
    expect(JSON.parse(init.body)).toEqual({ name: 'ACME' })
  })

  it('maps platform error bodies into ApiError with field details', async () => {
    const fetchMock = vi.fn().mockResolvedValue(
      mockResponse(400, {
        error: {
          code: 'validation_failed',
          message: 'request validation failed',
          details: [{ path: 'model_code', message: 'must match slug' }],
        },
      }),
    )
    vi.stubGlobal('fetch', fetchMock)

    await expect(http.patch('/api/v1/models/bad', {}, '"1"')).rejects.toMatchObject({
      status: 400,
      code: 'validation_failed',
      message: 'request validation failed',
      details: [{ path: 'model_code', message: 'must match slug' }],
    })
  })

  it('invokes the unauthorized handler on 401 responses', async () => {
    const onUnauthorized = vi.fn()
    setUnauthorizedHandler(onUnauthorized)
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(mockResponse(401, { error: { code: 'unauthorized', message: 'bad token' } })),
    )

    await expect(request('GET', '/api/v1/me')).rejects.toBeInstanceOf(ApiError)
    expect(onUnauthorized).toHaveBeenCalledTimes(1)
  })

  it('maps transport failures to a network error', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('Failed to fetch')))

    await expect(request('GET', '/api/v1/me')).rejects.toMatchObject({
      status: 0,
      code: 'network_error',
    })
  })

  it('returns the raw response text for byte-exact downloads', async () => {
    const raw = '{\n  "schema": 1\n}\n'
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(mockResponse(200, raw, { etag: '"9"' })))

    const response = await requestText('/api/v1/sync/bundle')

    expect(response.text).toBe(raw)
    expect(response.etag).toBe('"9"')
  })
})
