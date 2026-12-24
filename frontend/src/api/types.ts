export type Role = 'viewer' | 'editor' | 'admin'

export interface Me {
  user_id: string
  display_name: string
  role: Role
}

/** `GET /api/v1/meta`：平台版本与兄弟服务基址（深链用，非用户输入）。 */
export interface PlatformMeta {
  platform_version: string
  public_url: string | null
  integrations: {
    hub_base_url: string | null
  }
}

export interface FieldError {
  path: string
  message: string
}

export interface ApiErrorBody {
  error: {
    code: string
    message: string
    details?: FieldError[]
  }
}

export interface ListResponse<T> {
  items: T[]
  limit: number
  offset: number
}

export interface Vendor {
  vendor_id: string
  name: string
  aliases: string[]
  desc: string | null
  extensions: Record<string, unknown>
  created_at: number
  updated_at: number
}

export interface SemanticTag {
  semantic_id: string
  name: string
  data_type: string | null
  unit: string | null
  desc: string | null
}

export interface Category {
  category_id: string
  parent_id: string | null
  name: string
  desc: string | null
  semantic_tags: SemanticTag[]
  extensions: Record<string, unknown>
  created_at: number
  updated_at: number
}

export interface CategoryNode extends Category {
  children: CategoryNode[]
}

export interface ModelIdentifier {
  scheme: 'vendor_model' | 'gtin' | 'industry' | 'legacy'
  issuer: string
  value: string
  note: string | null
}

export interface DeviceModel {
  model_code: string
  vendor_id: string
  category_id: string
  model_no: string
  name: string | null
  desc: string | null
  identifiers: ModelIdentifier[]
  aliases: string[]
  oem_equivalents: string[]
  doc_refs: string[]
  status: 'active' | 'deprecated'
  extensions: Record<string, unknown>
  created_at: number
  updated_at: number
}

export interface VersionParam {
  name: string
  desc: string | null
  required: boolean
  example: string | null
}

export interface TagProps {
  history: boolean
  deadband: number | null
}

export interface TagTemplate {
  name: string
  semantic: string | null
  data_type: string
  unit: string | null
  rw: 'r' | 'rw'
  addr_template: string | null
  props: TagProps
  desc: string | null
  [key: string]: unknown
}

export interface SerialConfig {
  baud: number
  data_bits: number
  stop_bits: number
  parity: string
}

export interface CommProfile {
  profile_id: string
  protocol: string
  transport: string
  serial: SerialConfig | null
  addressing: Record<string, string>
  defaults: Record<string, string>
  capabilities: string[]
  desc: string | null
}

export interface VersionContent {
  params: VersionParam[]
  tags: TagTemplate[]
  comm_profiles: CommProfile[]
}

export interface Compat {
  breaking: boolean
  notes: string
}

export interface ModelVersion {
  model_code: string
  revision: number
  label: string | null
  status: 'draft' | 'published' | 'retired'
  hardware_rev: string | null
  firmware_range: string | null
  compat: Compat | null
  content: VersionContent
  content_hash: string | null
  edit_version: number
  created_at: number
  updated_at: number
  published_at: number | null
  retired_at: number | null
}

export interface Projection {
  name: string
  version: number
  output_schema: number
  rules: unknown
  status: 'draft' | 'published'
  content_hash: string | null
  edit_version: number
  created_at: number
  updated_at: number
  published_at: number | null
}

export interface BusinessField {
  name: string
  data_type: string
  semantic: string | null
  unit: string | null
  required: boolean
  desc: string | null
  [key: string]: unknown
}

export interface BusinessProfile {
  model_code: string
  profile_id: string
  name: string
  select: string[]
  extend: BusinessField[]
  status: 'draft' | 'published'
  desc: string | null
  edit_version: number
  created_at: number
  updated_at: number
  published_at: number | null
}

export type DocumentOwnerType = 'vendor' | 'model' | 'version'
export type DocumentType = 'datasheet' | 'manual' | 'wiring' | 'protocol' | 'certificate' | 'other'

export interface Document {
  doc_id: string
  owner_type: DocumentOwnerType
  owner_id: string
  doc_type: DocumentType
  title: string
  version: string | null
  lang: string | null
  uri: string
  checksum: string | null
  notes: string | null
  edit_version: number
  created_at: number
  updated_at: number
}

export interface User {
  user_id: string
  display_name: string
  role: Role
  disabled: boolean
  edit_version: number
  created_at: number
  updated_at: number
}

export interface CreateUserResponse extends User {
  token: string
}

export interface RotateTokenResponse {
  user_id: string
  token: string
}

export interface AuditRecord {
  id: number
  ts: number
  actor: string
  action: string
  entity_type: string
  entity_id: string
  detail: unknown
}

export interface SearchCandidate {
  model_code: string
  vendor_id: string
  vendor_name: string
  model_no: string
  name: string | null
  status: 'active' | 'deprecated'
  latest_published_revision: number | null
  matched_on: 'model_code' | 'model_no' | 'identifier' | 'alias' | 'oem' | 'name'
  score: number
}

export interface SearchResponse {
  status: 'unique' | 'ambiguous' | 'none'
  candidates: SearchCandidate[]
}

export interface BundleEnvelope {
  schema: number
  projection: string
  generated_at: number
  models: Array<Record<string, unknown>>
  attachments?: Record<string, unknown>
}

