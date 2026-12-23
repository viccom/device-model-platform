import { describe, expect, it } from 'vitest'
import {
  defaultProjectionRules,
  extractProjectionInclude,
  summarizeProjectionRules,
} from './rules'

describe('projection rules helpers', () => {
  it('unwraps include rules and fills defaults for omitted fields', () => {
    const include = extractProjectionInclude({
      include: { tags: ['tag:ua'], embed_documents: true },
    })

    expect(include.tags).toEqual(['tag:ua'])
    expect(include.tag_fields).toEqual([
      'name',
      'semantic',
      'data_type',
      'unit',
      'rw',
      'addr_template',
      'props',
      'desc',
    ])
    expect(include.extensions).toEqual(['x_*'])
    expect(include.comm_profiles).toBe('all')
    expect(include.embed_business_profiles).toBe(false)
    expect(include.business_profile).toBeNull()
    expect(include.embed_documents).toBe(true)
  })

  it('accepts flat rules without the include wrapper', () => {
    const include = extractProjectionInclude({
      tags: 'all',
      tag_fields: ['name', 'unit'],
      extensions: ['x_scale'],
      comm_profiles: ['mb-tcp'],
    })

    expect(include.tag_fields).toEqual(['name', 'unit'])
    expect(include.extensions).toEqual(['x_scale'])
    expect(include.comm_profiles).toEqual(['mb-tcp'])
  })

  it('summarizes selectors and embed switches deterministically', () => {
    const summary = summarizeProjectionRules({
      include: {
        tags: ['tag:ua', 'tag:energy_import'],
        tag_fields: ['name', 'unit'],
        extensions: [],
        comm_profiles: 'all',
        embed_business_profiles: true,
        business_profile: 'billing',
        embed_documents: true,
      },
    })

    expect(summary).toBe(
      'tags=tag:ua,tag:energy_import; tag_fields=name,unit; extensions=none; comm_profiles=all; business_profile=billing; embed_profiles=true; embed_docs=true',
    )
  })

  it('returns isolated default rules', () => {
    const first = defaultProjectionRules()
    const second = defaultProjectionRules()
    first.include.extensions.push('x_extra')

    expect(second.include.tags).toBe('all')
    expect(second.include.extensions).toEqual(['x_*'])
  })
})
