export const DEFAULT_TAG_FIELDS = [
  'name',
  'semantic',
  'data_type',
  'unit',
  'rw',
  'addr_template',
  'props',
  'desc',
] as const

export type ProjectionSelection = 'all' | string[]

export interface ProjectionIncludeView {
  tags: ProjectionSelection
  tag_fields: string[]
  extensions: string[]
  comm_profiles: ProjectionSelection
  embed_business_profiles: boolean
  business_profile: string | null
  embed_documents: boolean
}

export interface ProjectionRulesBody {
  include: ProjectionIncludeView
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

function readSelection(value: unknown, fallback: ProjectionSelection): ProjectionSelection {
  if (value === 'all') return 'all'
  if (Array.isArray(value)) return value.filter((item): item is string => typeof item === 'string')
  return fallback
}

function readStringArray(value: unknown, fallback: readonly string[]): string[] {
  if (!Array.isArray(value)) return [...fallback]
  return value.filter((item): item is string => typeof item === 'string')
}

function readBoolean(value: unknown, fallback: boolean): boolean {
  return typeof value === 'boolean' ? value : fallback
}

export function defaultProjectionInclude(): ProjectionIncludeView {
  return {
    tags: 'all',
    tag_fields: [...DEFAULT_TAG_FIELDS],
    extensions: ['x_*'],
    comm_profiles: 'all',
    embed_business_profiles: false,
    business_profile: null,
    embed_documents: false,
  }
}

export function extractProjectionInclude(rules: unknown): ProjectionIncludeView {
  const defaults = defaultProjectionInclude()
  if (!isRecord(rules)) return defaults
  const source = isRecord(rules.include) ? rules.include : rules

  return {
    tags: readSelection(source.tags, defaults.tags),
    tag_fields: readStringArray(source.tag_fields, defaults.tag_fields),
    extensions: readStringArray(source.extensions, defaults.extensions),
    comm_profiles: readSelection(source.comm_profiles, defaults.comm_profiles),
    embed_business_profiles: readBoolean(
      source.embed_business_profiles,
      defaults.embed_business_profiles,
    ),
    business_profile:
      typeof source.business_profile === 'string' && source.business_profile.trim()
        ? source.business_profile.trim()
        : null,
    embed_documents: readBoolean(source.embed_documents, defaults.embed_documents),
  }
}

function selectionSummary(value: ProjectionSelection): string {
  if (value === 'all') return 'all'
  return value.length ? value.join(',') : 'none'
}

function listSummary(value: string[]): string {
  return value.length ? value.join(',') : 'none'
}

export function summarizeProjectionRules(rules: unknown): string {
  const include = extractProjectionInclude(rules)
  const parts = [
    `tags=${selectionSummary(include.tags)}`,
    `tag_fields=${listSummary(include.tag_fields)}`,
    `extensions=${listSummary(include.extensions)}`,
    `comm_profiles=${selectionSummary(include.comm_profiles)}`,
  ]
  if (include.business_profile) parts.push(`business_profile=${include.business_profile}`)
  parts.push(`embed_profiles=${include.embed_business_profiles}`)
  parts.push(`embed_docs=${include.embed_documents}`)
  return parts.join('; ')
}

export function defaultProjectionRules(): ProjectionRulesBody {
  return { include: defaultProjectionInclude() }
}
