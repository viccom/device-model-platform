import type { ApiErrorBody, FieldError } from './types'

const TOKEN_KEY = 'dmp_token'
const API_BASE = import.meta.env.VITE_API_BASE ?? ''

export class ApiError extends Error {
  readonly status: number
  readonly code: string
  readonly details: FieldError[]

  constructor(status: number, code: string, message: string, details: FieldError[] = []) {
    super(message)
    this.name = 'ApiError'
    this.status = status
    this.code = code
    this.details = details
  }
}

type UnauthorizedHandler = () => void
let unauthorizedHandler: UnauthorizedHandler | null = null

export function setUnauthorizedHandler(handler: UnauthorizedHandler | null): void {
  unauthorizedHandler = handler
}

export function getStoredToken(): string | null {
  try {
    return window.localStorage.getItem(TOKEN_KEY)
  } catch {
    return null
  }
}

export function storeToken(token: string | null): void {
  try {
    if (token) window.localStorage.setItem(TOKEN_KEY, token)
    else window.localStorage.removeItem(TOKEN_KEY)
  } catch {
    /* storage unavailable */
  }
}

export const TOKEN_STORAGE_KEY = TOKEN_KEY

export type QueryValue = string | number | boolean | undefined | null

export interface RequestOptions {
  query?: Record<string, QueryValue>
  body?: unknown
  etag?: string | null
  auth?: boolean
}

export interface ApiResponse<T> {
  data: T
  etag: string | null
}

async function send(method: string, path: string, options: RequestOptions = {}): Promise<Response> {
  const { query, body, etag, auth = true } = options
  const params = new URLSearchParams()
  if (query) {
    for (const [key, value] of Object.entries(query)) {
      if (value === undefined || value === null || value === '') continue
      params.set(key, String(value))
    }
  }
  const qs = params.toString()
  const url = `${API_BASE}${path}${qs ? `?${qs}` : ''}`
  const headers: Record<string, string> = { Accept: 'application/json' }
  if (body !== undefined) headers['Content-Type'] = 'application/json'
  if (auth) {
    const token = getStoredToken()
    if (token) headers.Authorization = `Bearer ${token}`
  }
  if (etag) headers['If-Match'] = etag

  let response: Response
  try {
    response = await fetch(url, {
      method,
      headers,
      body: body === undefined ? undefined : JSON.stringify(body),
    })
  } catch (error) {
    throw new ApiError(0, 'network_error', `网络错误：${error instanceof Error ? error.message : String(error)}`)
  }
  return response
}

export async function requestText(
  path: string,
  options: RequestOptions = {},
): Promise<{ text: string; etag: string | null }> {
  const response = await send('GET', path, options)
  const text = await response.text()
  if (!response.ok) return throwApiError(response, text)
  return { text, etag: response.headers.get('etag') }
}

export async function request<T>(method: string, path: string, options: RequestOptions = {}): Promise<ApiResponse<T>> {
  const response = await send(method, path, options)
  const text = await response.text()
  if (!response.ok) return throwApiError(response, text)
  let parsed: unknown = null
  if (text) {
    try {
      parsed = JSON.parse(text)
    } catch {
      parsed = text
    }
  }
  return { data: parsed as T, etag: response.headers.get('etag') }
}

async function throwApiError(response: Response, text: string): Promise<never> {
  let parsed: unknown = null
  if (text) {
    try {
      parsed = JSON.parse(text)
    } catch {
      parsed = text
    }
  }
  const errorBody =
    parsed && typeof parsed === 'object' && 'error' in parsed
      ? (parsed as ApiErrorBody).error
      : null
  const code = errorBody?.code ?? `http_${response.status}`
  const message =
    errorBody?.message ?? (typeof parsed === 'string' && parsed ? parsed : `HTTP ${response.status}`)
  const details = errorBody?.details ?? []
  if (response.status === 401) unauthorizedHandler?.()
  throw new ApiError(response.status, code, message, details)
}

export const http = {
  get: <T>(path: string, options?: RequestOptions) => request<T>('GET', path, options),
  text: (path: string, options?: RequestOptions) => requestText(path, options),
  post: <T>(path: string, body?: unknown, options?: RequestOptions) =>
    request<T>('POST', path, { ...options, body }),
  patch: <T>(path: string, body: unknown, etag: string | null, options?: RequestOptions) =>
    request<T>('PATCH', path, { ...options, body, etag }),
  delete: <T>(path: string, etag: string | null, options?: RequestOptions) =>
    request<T>('DELETE', path, { ...options, etag }),
}
