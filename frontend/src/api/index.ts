import { http } from './client'
import type {
  AuditRecord,
  BundleEnvelope,
  BusinessField,
  BusinessProfile,
  Category,
  CategoryNode,
  Compat,
  CreateUserResponse,
  DeviceModel,
  Document,
  DocumentOwnerType,
  DocumentType,
  ListResponse,
  Me,
  PlatformMeta,
  ModelIdentifier,
  ModelVersion,
  Projection,
  Role,
  RotateTokenResponse,
  SearchResponse,
  SemanticTag,
  User,
  Vendor,
  VersionContent,
} from './types'

export interface CreateVendorPayload {
  vendor_id: string
  name: string
  aliases?: string[]
  desc?: string
  extensions?: Record<string, unknown>
}

export interface PatchVendorPayload {
  name?: string
  aliases?: string[]
  desc?: string | null
  extensions?: Record<string, unknown>
}

export interface CreateCategoryPayload {
  category_id: string
  parent_id?: string
  name: string
  desc?: string
  semantic_tags?: SemanticTag[]
  extensions?: Record<string, unknown>
}

export interface PatchCategoryPayload {
  parent_id?: string | null
  name?: string
  desc?: string | null
  semantic_tags?: SemanticTag[]
  extensions?: Record<string, unknown>
}

export interface CreateModelPayload {
  model_code: string
  vendor_id: string
  category_id: string
  model_no: string
  name?: string
  desc?: string
  identifiers?: ModelIdentifier[]
  aliases?: string[]
  oem_equivalents?: string[]
  status?: 'active' | 'deprecated'
  extensions?: Record<string, unknown>
}

export interface PatchModelPayload {
  vendor_id?: string
  category_id?: string
  model_no?: string
  name?: string | null
  desc?: string | null
  identifiers?: ModelIdentifier[]
  aliases?: string[]
  oem_equivalents?: string[]
  status?: 'active' | 'deprecated'
  extensions?: Record<string, unknown>
}

export interface CreateVersionPayload {
  label?: string
  hardware_rev?: string
  firmware_range?: string
  compat?: Compat
  from_revision?: number
  content?: VersionContent
}

export interface PatchVersionPayload {
  label?: string | null
  hardware_rev?: string | null
  firmware_range?: string | null
  compat?: Compat | null
  content?: VersionContent
}

export interface CreateProjectionPayload {
  name: string
  version: number
  output_schema: number
  rules?: unknown
}

export interface PatchProjectionPayload {
  output_schema?: number
  rules?: unknown
}

export interface CreateBusinessProfilePayload {
  profile_id: string
  name: string
  select?: string[]
  extend?: BusinessField[]
  desc?: string
}

export interface PatchBusinessProfilePayload {
  name?: string
  select?: string[]
  extend?: BusinessField[]
  desc?: string | null
}

export interface CreateDocumentPayload {
  doc_id?: string
  owner_type: DocumentOwnerType
  owner_id: string
  doc_type: DocumentType
  title: string
  version?: string
  lang?: string
  uri: string
  checksum?: string
  notes?: string
}

export interface PatchDocumentPayload {
  owner_type?: DocumentOwnerType
  owner_id?: string
  doc_type?: DocumentType
  title?: string
  version?: string | null
  lang?: string | null
  uri?: string
  checksum?: string | null
  notes?: string | null
}

export interface CreateUserPayload {
  user_id: string
  display_name: string
  role: Role
}

export interface PatchUserPayload {
  display_name?: string
  role?: Role
  disabled?: boolean
}

export interface BundleQuery {
  projection: string
  models?: string
  vendor?: string
  category?: string
  include_retired?: boolean
}

const segment = (value: string | number) => encodeURIComponent(String(value))

export const api = {
  me: () => http.get<Me>('/api/v1/me'),
  meta: () => http.get<PlatformMeta>('/api/v1/meta'),
  health: () => http.get<{ status: string }>('/healthz', { auth: false }),
  ready: () => http.get<{ status: string; reason?: string }>('/readyz', { auth: false }),
  search: (params: { q: string; vendor_id?: string; category_id?: string; limit?: number }) =>
    http.get<SearchResponse>('/api/v1/search', { query: params }),
  bundle: (params: BundleQuery) => http.get<BundleEnvelope>('/api/v1/sync/bundle', { query: { ...params } }),
  bundleText: (params: BundleQuery) =>
    http.text('/api/v1/sync/bundle', { query: { ...params } }),

  vendors: {
    list: (params: { q?: string; limit?: number; offset?: number } = {}) =>
      http.get<ListResponse<Vendor>>('/api/v1/vendors', { query: params }),
    get: (vendorId: string) => http.get<Vendor>(`/api/v1/vendors/${segment(vendorId)}`),
    create: (payload: CreateVendorPayload) => http.post<Vendor>('/api/v1/vendors', payload),
    patch: (vendorId: string, payload: PatchVendorPayload, etag: string | null) =>
      http.patch<Vendor>(`/api/v1/vendors/${segment(vendorId)}`, payload, etag),
  },

  categories: {
    list: () => http.get<{ items: CategoryNode[] }>('/api/v1/categories'),
    get: (categoryId: string) => http.get<Category>(`/api/v1/categories/${segment(categoryId)}`),
    create: (payload: CreateCategoryPayload) => http.post<Category>('/api/v1/categories', payload),
    patch: (categoryId: string, payload: PatchCategoryPayload, etag: string | null) =>
      http.patch<Category>(`/api/v1/categories/${segment(categoryId)}`, payload, etag),
  },

  models: {
    list: (params: { q?: string; vendor_id?: string; category_id?: string; status?: string; limit?: number; offset?: number } = {}) =>
      http.get<ListResponse<DeviceModel>>('/api/v1/models', { query: params }),
    get: (modelCode: string) => http.get<DeviceModel>(`/api/v1/models/${segment(modelCode)}`),
    create: (payload: CreateModelPayload) => http.post<DeviceModel>('/api/v1/models', payload),
    patch: (modelCode: string, payload: PatchModelPayload, etag: string | null) =>
      http.patch<DeviceModel>(`/api/v1/models/${segment(modelCode)}`, payload, etag),
  },

  versions: {
    list: (modelCode: string, status?: string) =>
      http.get<{ items: ModelVersion[] }>(`/api/v1/models/${segment(modelCode)}/versions`, {
        query: { status },
      }),
    get: (modelCode: string, revision: number) =>
      http.get<ModelVersion>(`/api/v1/models/${segment(modelCode)}/versions/${revision}`),
    create: (modelCode: string, payload: CreateVersionPayload) =>
      http.post<ModelVersion>(`/api/v1/models/${segment(modelCode)}/versions`, payload),
    patch: (modelCode: string, revision: number, payload: PatchVersionPayload, etag: string | null) =>
      http.patch<ModelVersion>(`/api/v1/models/${segment(modelCode)}/versions/${revision}`, payload, etag),
    delete: (modelCode: string, revision: number, etag: string | null) =>
      http.delete<{ model_code: string; revision: number; deleted: boolean }>(
        `/api/v1/models/${segment(modelCode)}/versions/${revision}`,
        etag,
      ),
    publish: (modelCode: string, revision: number) =>
      http.post<{ model_code: string; revision: number; status: string; content_hash: string }>(
        `/api/v1/models/${segment(modelCode)}/versions/${revision}/publish`,
        {},
      ),
    retire: (modelCode: string, revision: number) =>
      http.post<{ model_code: string; revision: number; status: string }>(
        `/api/v1/models/${segment(modelCode)}/versions/${revision}/retire`,
        {},
      ),
  },

  projections: {
    list: () => http.get<{ items: Projection[] }>('/api/v1/projections'),
    get: (name: string, version: number) =>
      http.get<Projection>(`/api/v1/projections/${segment(name)}/${version}`),
    create: (payload: CreateProjectionPayload) => http.post<Projection>('/api/v1/projections', payload),
    patch: (name: string, version: number, payload: PatchProjectionPayload, etag: string | null) =>
      http.patch<Projection>(`/api/v1/projections/${segment(name)}/${version}`, payload, etag),
    delete: (name: string, version: number, etag: string | null) =>
      http.delete<{ name: string; version: number; deleted: boolean }>(
        `/api/v1/projections/${segment(name)}/${version}`,
        etag,
      ),
    publish: (name: string, version: number) =>
      http.post<{ name: string; version: number; status: string; content_hash: string }>(
        `/api/v1/projections/${segment(name)}/${version}/publish`,
        {},
      ),
  },

  profiles: {
    list: (modelCode: string, status?: string) =>
      http.get<{ items: BusinessProfile[] }>(`/api/v1/models/${segment(modelCode)}/business-profiles`, {
        query: { status },
      }),
    get: (modelCode: string, profileId: string) =>
      http.get<BusinessProfile>(
        `/api/v1/models/${segment(modelCode)}/business-profiles/${segment(profileId)}`,
      ),
    create: (modelCode: string, payload: CreateBusinessProfilePayload) =>
      http.post<BusinessProfile>(`/api/v1/models/${segment(modelCode)}/business-profiles`, payload),
    patch: (modelCode: string, profileId: string, payload: PatchBusinessProfilePayload, etag: string | null) =>
      http.patch<BusinessProfile>(
        `/api/v1/models/${segment(modelCode)}/business-profiles/${segment(profileId)}`,
        payload,
        etag,
      ),
    delete: (modelCode: string, profileId: string, etag: string | null) =>
      http.delete<{ model_code: string; profile_id: string; deleted: boolean }>(
        `/api/v1/models/${segment(modelCode)}/business-profiles/${segment(profileId)}`,
        etag,
      ),
    publish: (modelCode: string, profileId: string) =>
      http.post<{ model_code: string; profile_id: string; status: string }>(
        `/api/v1/models/${segment(modelCode)}/business-profiles/${segment(profileId)}/publish`,
        {},
      ),
  },

  documents: {
    list: (params: { owner_type?: DocumentOwnerType; owner_id?: string; doc_type?: DocumentType; limit?: number; offset?: number } = {}) =>
      http.get<ListResponse<Document>>('/api/v1/documents', { query: params }),
    get: (docId: string) => http.get<Document>(`/api/v1/documents/${segment(docId)}`),
    create: (payload: CreateDocumentPayload) => http.post<Document>('/api/v1/documents', payload),
    patch: (docId: string, payload: PatchDocumentPayload, etag: string | null) =>
      http.patch<Document>(`/api/v1/documents/${segment(docId)}`, payload, etag),
    delete: (docId: string, etag: string | null) =>
      http.delete<{ doc_id: string; deleted: boolean }>(`/api/v1/documents/${segment(docId)}`, etag),
  },

  users: {
    list: () => http.get<{ items: User[] }>('/api/v1/users'),
    create: (payload: CreateUserPayload) => http.post<CreateUserResponse>('/api/v1/users', payload),
    patch: (userId: string, payload: PatchUserPayload, etag: string | null) =>
      http.patch<User>(`/api/v1/users/${segment(userId)}`, payload, etag),
    rotateToken: (userId: string) =>
      http.post<RotateTokenResponse>(`/api/v1/users/${segment(userId)}/token`, {}),
  },

  audit: {
    list: (params: { entity_type?: string; entity_id?: string; action?: string; limit?: number; offset?: number } = {}) =>
      http.get<{ items: AuditRecord[]; limit: number; offset: number }>('/api/v1/audit', { query: params }),
  },
}

