import type { Page, Route } from '@playwright/test'

const now = 1_766_500_000
const hashA = `sha256:${'a'.repeat(64)}`
const hashB = `sha256:${'b'.repeat(64)}`

const vendor = {
  vendor_id: 'acme',
  name: 'ACME Electric',
  aliases: ['ACME'],
  desc: '工业计量与配电设备',
  extensions: {},
  created_at: now,
  updated_at: now,
}

const category = {
  category_id: 'meter',
  parent_id: null,
  name: '电表',
  desc: '电能计量设备',
  semantic_tags: [
    { semantic_id: 'meter.voltage_a', name: 'A 相电压', data_type: 'f32', unit: 'V', desc: null },
  ],
  extensions: {},
  created_at: now,
  updated_at: now,
  children: [],
}

const model = {
  model_code: 'acme-dtz341',
  vendor_id: 'acme',
  category_id: 'meter',
  model_no: 'DTZ341',
  name: '三相多功能电表',
  desc: '支持 Modbus RTU/TCP 的三相四线多功能电表。',
  identifiers: [{ scheme: 'gtin', issuer: 'GS1', value: '6951234567890', note: null }],
  aliases: ['DTZ-341', 'DTZ341'],
  oem_equivalents: [],
  doc_refs: [],
  status: 'active',
  extensions: {},
  created_at: now,
  updated_at: now,
}

const versionContent = {
  params: [{ name: 'base', desc: '寄存器基址', required: true, example: '100' }],
  tags: [
    {
      name: 'ua',
      semantic: 'meter.voltage_a',
      data_type: 'f32',
      unit: 'V',
      rw: 'r',
      addr_template: 'holding:{base}:f32',
      props: { history: true, deadband: 0.1 },
      desc: 'A 相电压',
      x_scale: 0.1,
    },
  ],
  comm_profiles: [
    {
      profile_id: 'mb-tcp',
      protocol: 'modbus-tcp',
      transport: 'tcp',
      serial: null,
      addressing: { unit_id: '1' },
      defaults: { timeout_ms: '1000' },
      capabilities: ['read'],
      desc: null,
    },
  ],
}

const publishedRev1 = {
  model_code: 'acme-dtz341',
  revision: 1,
  label: '2026 年款',
  status: 'published',
  hardware_rev: 'A',
  firmware_range: '>=1.0',
  compat: null,
  content: versionContent,
  content_hash: hashA,
  edit_version: 2,
  created_at: now,
  updated_at: now,
  published_at: now,
  retired_at: null,
}

const draftRev2 = {
  ...publishedRev1,
  revision: 2,
  label: '2027 年款',
  status: 'draft',
  hardware_rev: 'B',
  content_hash: null,
  edit_version: 1,
  published_at: null,
}

const projection = {
  name: 'rs-iot-edge',
  version: 3,
  output_schema: 1,
  rules: {
    include: {
      tags: 'all',
      tag_fields: ['name', 'semantic', 'data_type', 'unit', 'rw', 'addr_template', 'props', 'desc'],
      extensions: ['x_*'],
      comm_profiles: 'all',
      embed_business_profiles: false,
      business_profile: null,
      embed_documents: false,
    },
  },
  status: 'published',
  content_hash: hashB,
  edit_version: 2,
  created_at: now,
  updated_at: now,
  published_at: now,
}

const candidate = {
  model_code: 'acme-dtz341',
  vendor_id: 'acme',
  vendor_name: 'ACME Electric',
  model_no: 'DTZ341',
  name: '三相多功能电表',
  status: 'active',
  latest_published_revision: 1,
  matched_on: 'model_no',
  score: 0.96,
}

function ok(route: Route, body: unknown, headers: Record<string, string> = {}) {
  return route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(body), headers })
}

export interface MockApiHandle {
  calls: string[]
}

export async function installMockApi(page: Page, role: 'viewer' | 'editor' | 'admin' = 'admin'): Promise<MockApiHandle> {
  const calls: string[] = []
  let publishedRev2 = false
  const currentRev2 = () => (publishedRev2 ? { ...draftRev2, status: 'published', content_hash: hashA, edit_version: 2, published_at: now } : draftRev2)

  await page.route('**/healthz', (route) => ok(route, { status: 'ok' }))
  await page.route('**/readyz', (route) => ok(route, { status: 'ready' }))

  await page.route('**/api/v1/**', async (route) => {
    const request = route.request()
    const url = new URL(request.url())
    const path = decodeURIComponent(url.pathname)
    const method = request.method()
    calls.push(`${method} ${path}`)
    const etag = { ETag: '"1"' }

    if (path === '/api/v1/me') {
      return ok(route, {
        user_id: role === 'admin' ? 'bootstrap' : `${role}1`,
        display_name: role === 'admin' ? 'Bootstrap Admin' : `${role} 用户`,
        role,
      })
    }
    if (path === '/api/v1/meta') {
      return ok(route, {
        platform_version: '0.1.0',
        public_url: null,
        integrations: { hub_base_url: 'https://hub.example' },
      })
    }
    if (path === '/api/v1/search') {
      const query = (url.searchParams.get('q') ?? '').toLowerCase()
      if (query === 'dtz341') return ok(route, { status: 'unique', candidates: [candidate] })
      if (query.startsWith('dtz')) {
        return ok(route, {
          status: 'ambiguous',
          candidates: [candidate, { ...candidate, model_code: 'acme-dtz341b', model_no: 'DTZ341B', score: 0.86 }],
        })
      }
      return ok(route, { status: 'none', candidates: [] })
    }
    if (path === '/api/v1/vendors' && method === 'GET') {
      return ok(route, { items: [vendor], limit: 200, offset: 0 })
    }
    if (path === '/api/v1/vendors' && method === 'POST') {
      const body = request.postDataJSON() as { vendor_id: string; name: string }
      return route.fulfill({
        status: 201,
        contentType: 'application/json',
        headers: { ETag: '"1"' },
        body: JSON.stringify({
          vendor_id: body.vendor_id,
          name: body.name,
          aliases: [],
          desc: null,
          extensions: {},
          created_at: now,
          updated_at: now,
        }),
      })
    }
    if (path === '/api/v1/categories' && method === 'GET') {
      return ok(route, { items: [category] })
    }
    if (path === '/api/v1/models' && method === 'GET') {
      return ok(route, { items: [model], limit: 50, offset: 0 })
    }
    if (path === '/api/v1/models/acme-dtz341' && method === 'GET') {
      return ok(route, model, etag)
    }
    if (path === '/api/v1/models/acme-dtz341/versions' && method === 'GET') {
      return ok(route, { items: [currentRev2(), publishedRev1] })
    }
    if (path === '/api/v1/models/acme-dtz341/versions/1' && method === 'GET') {
      return ok(route, publishedRev1, { ETag: '"2"' })
    }
    if (path === '/api/v1/models/acme-dtz341/versions/2' && method === 'GET') {
      return ok(route, currentRev2(), etag)
    }
    if (path === '/api/v1/models/acme-dtz341/versions/2/publish' && method === 'POST') {
      publishedRev2 = true
      return ok(route, { model_code: 'acme-dtz341', revision: 2, status: 'published', content_hash: hashA })
    }
    if (path === '/api/v1/models/acme-dtz341/business-profiles' && method === 'GET') {
      return ok(route, { items: [] })
    }
    if (path === '/api/v1/projections' && method === 'GET') {
      return ok(route, { items: [projection] })
    }
    if (path === '/api/v1/documents' && method === 'GET') {
      return ok(route, { items: [], limit: 50, offset: 0 })
    }
    if (path === '/api/v1/documents' && method === 'POST') {
      const body = request.postDataJSON() as {
        owner_type: string
        owner_id: string
        doc_type: string
        title: string
        uri: string
      }
      return route.fulfill({
        status: 201,
        contentType: 'application/json',
        headers: { ETag: '"1"' },
        body: JSON.stringify({
          doc_id: 'doc-e2e-1',
          owner_type: body.owner_type,
          owner_id: body.owner_id,
          doc_type: body.doc_type,
          title: body.title,
          version: null,
          lang: null,
          uri: body.uri,
          checksum: null,
          notes: null,
          edit_version: 1,
          created_at: now,
          updated_at: now,
        }),
      })
    }
    if (path === '/api/v1/audit' && method === 'GET') {
      return ok(route, {
        items: [
          {
            id: 1,
            ts: now,
            actor: 'bootstrap',
            action: 'version.publish',
            entity_type: 'model_version',
            entity_id: 'acme-dtz341@1',
            detail: { content_hash: hashA },
          },
        ],
        limit: 5,
        offset: 0,
      })
    }
    if (path === '/api/v1/users' && method === 'GET') {
      return ok(route, {
        items: [
          {
            user_id: 'bootstrap',
            display_name: 'Bootstrap Admin',
            role: 'admin',
            disabled: false,
            created_at: now,
            updated_at: now,
          },
        ],
      })
    }
    if (path === '/api/v1/sync/bundle' && method === 'GET') {
      return ok(route, {
        schema: 1,
        projection: 'rs-iot-edge@3',
        generated_at: now,
        models: [
          {
            model_id: 'acme-dtz341@1',
            vendor: 'ACME Electric',
            model_no: 'DTZ341',
            tags: versionContent.tags,
          },
        ],
      })
    }

    return route.fulfill({
      status: 404,
      contentType: 'application/json',
      body: JSON.stringify({ error: { code: 'not_found', message: `unhandled mock route ${method} ${path}` } }),
    })
  })

  return { calls }
}
