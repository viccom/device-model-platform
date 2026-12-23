<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import AppIcon from '@/components/AppIcon.vue'
import AppTabs from '@/components/AppTabs.vue'
import BundlePreview from '@/components/BundlePreview.vue'
import BusinessProfileFormModal from '@/components/BusinessProfileFormModal.vue'
import DocumentFormModal from '@/components/DocumentFormModal.vue'
import EmptyState from '@/components/EmptyState.vue'
import JsonViewer from '@/components/JsonViewer.vue'
import ModelFormModal from '@/components/ModelFormModal.vue'
import PageHeader from '@/components/PageHeader.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import VersionCreateModal from '@/components/VersionCreateModal.vue'
import { api } from '@/api'
import type { BusinessProfile, DeviceModel, Document, ModelVersion } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useCatalogStore, projectionKey } from '@/stores/catalog'
import { useToastStore } from '@/stores/toast'
import { useUiStore } from '@/stores/ui'
import { copyText } from '@/utils/clipboard'
import { apiErrorText } from '@/utils/errors'
import {
  documentTypeLabel,
  formatTime,
  shortHash,
} from '@/utils/format'

const props = defineProps<{ code: string }>()
const router = useRouter()
const auth = useAuthStore()
const catalog = useCatalogStore()
const toast = useToastStore()
const ui = useUiStore()

const model = ref<DeviceModel | null>(null)
const versions = ref<ModelVersion[]>([])
const documents = ref<Document[]>([])
const profiles = ref<BusinessProfile[]>([])
const loading = ref(true)
const error = ref<string | null>(null)
const activeTab = ref('versions')
const editModelOpen = ref(false)
const versionCreateOpen = ref(false)
const documentModalOpen = ref(false)
const editingDocument = ref<Document | null>(null)
const profileModalOpen = ref(false)
const editingProfile = ref<BusinessProfile | null>(null)
const bundleProjection = ref('')
const bundleVersion = ref<number | null>(null)
let loadSeq = 0

const sortedVersions = computed(() =>
  [...versions.value].sort((left, right) => right.revision - left.revision),
)
const publishedVersions = computed(() => sortedVersions.value.filter((version) => version.status === 'published'))
const latestPublished = computed(() => publishedVersions.value[0] ?? null)
const latestAny = computed(() => latestPublished.value ?? sortedVersions.value[0] ?? null)
const publishedProjections = computed(() => catalog.publishedProjections)
const bundleModels = computed(() =>
  bundleVersion.value == null ? props.code : `${props.code}@${bundleVersion.value}`,
)
const tabs = computed(() => [
  { id: 'versions', label: `版本 ${versions.value.length}` },
  { id: 'documents', label: `资料 ${documents.value.length}` },
  { id: 'profiles', label: `业务子集 ${profiles.value.length}` },
  { id: 'identifiers', label: '标识与别名' },
  { id: 'bundle', label: 'Bundle' },
])
const canWrite = computed(() => auth.can('editor'))
const canPublish = computed(() => auth.can('admin'))
const modelExtensions = computed(() => model.value?.extensions ?? {})

function ensureBundleDefaults() {
  bundleVersion.value = latestPublished.value?.revision ?? null
  const first = publishedProjections.value[0]
  if (!first || !publishedProjections.value.some((projection) => projectionKey(projection) === bundleProjection.value)) {
    bundleProjection.value = first ? projectionKey(first) : ''
  }
}

async function loadDocuments() {
  const response = await api.documents.list({ owner_type: 'model', owner_id: props.code, limit: 200 })
  documents.value = response.data.items
}

async function loadProfiles() {
  const response = await api.profiles.list(props.code)
  profiles.value = response.data.items
}

async function load() {
  const seq = ++loadSeq
  loading.value = true
  error.value = null
  try {
    await Promise.all([
      catalog.loadVendors(),
      catalog.loadCategories(),
      catalog.loadProjections(),
    ])
    const [modelRes, versionRes, documentRes, profileRes] = await Promise.all([
      api.models.get(props.code),
      api.versions.list(props.code),
      api.documents.list({ owner_type: 'model', owner_id: props.code, limit: 200 }),
      api.profiles.list(props.code),
    ])
    if (seq !== loadSeq) return
    model.value = modelRes.data
    versions.value = versionRes.data.items
    documents.value = documentRes.data.items
    profiles.value = profileRes.data.items
    ensureBundleDefaults()
  } catch (err) {
    if (seq !== loadSeq) return
    error.value = apiErrorText(err)
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

function openNewDocument() {
  editingDocument.value = null
  documentModalOpen.value = true
}

function openEditDocument(document: Document) {
  editingDocument.value = document
  documentModalOpen.value = true
}

async function onDocumentSaved() {
  await loadDocuments()
}

function openNewProfile() {
  editingProfile.value = null
  profileModalOpen.value = true
}

function openEditProfile(profile: BusinessProfile) {
  editingProfile.value = profile
  profileModalOpen.value = true
}

async function onProfileSaved() {
  await loadProfiles()
}

async function publishProfile(profile: BusinessProfile) {
  const confirmed = await ui.confirm({
    title: '发布业务子集',
    message: `发布「${profile.name}」（${profile.profile_id}）后内容冻结，后续修改需新建子集。`,
    confirmText: '发布',
  })
  if (!confirmed) return
  try {
    await api.profiles.publish(props.code, profile.profile_id)
    toast.success('业务子集已发布')
    await loadProfiles()
  } catch (err) {
    toast.error(apiErrorText(err))
  }
}

async function deleteProfile(profile: BusinessProfile) {
  const confirmed = await ui.confirm({
    title: '删除草稿业务子集',
    message: `确定删除草稿「${profile.name}」（${profile.profile_id}）？此操作不可撤销。`,
    confirmText: '删除',
    danger: true,
  })
  if (!confirmed) return
  try {
    const latest = await api.profiles.get(props.code, profile.profile_id)
    await api.profiles.delete(props.code, profile.profile_id, latest.etag)
    toast.success('业务子集已删除')
    await loadProfiles()
  } catch (err) {
    toast.error(apiErrorText(err))
  }
}

function onModelSaved(saved: DeviceModel) {
  model.value = saved
  editModelOpen.value = false
  void catalog.loadModels(true)
}

function onVersionCreated(version: ModelVersion) {
  versionCreateOpen.value = false
  void router.push(`/models/${encodeURIComponent(props.code)}/versions/${version.revision}`)
}

async function copyVersionHash(hash: string | null) {
  if (!hash) return
  const ok = await copyText(hash)
  if (ok) toast.success('content_hash 已复制')
  else toast.error('复制失败，请手动选择')
}

watch(
  () => props.code,
  () => void load(),
  { immediate: true },
)
</script>

<template>
  <div class="crumb">
    <button type="button" @click="router.push('/models')">型号</button>
    <AppIcon name="chevron" :size="12" />
    <span class="mono">{{ code }}</span>
  </div>

  <div v-if="loading" class="stack">
    <div class="card card-body"><div class="skeleton" style="width: 30%" /><div class="skeleton" style="width: 60%; margin-top: 12px" /></div>
    <div class="stat-grid">
      <div v-for="index in 4" :key="index" class="card stat-card"><div class="skeleton" style="width: 50%" /><div class="skeleton" style="width: 32%; margin-top: 12px; height: 26px" /></div>
    </div>
  </div>

  <div v-else-if="error || !model">
    <div class="banner error" role="alert">
      <AppIcon name="alert" :size="16" />{{ error ?? '型号不存在' }}
      <button class="btn btn-sm banner-action" @click="router.push('/models')">返回型号列表</button>
    </div>
    <button class="btn" @click="load">重试</button>
  </div>

  <template v-else>
    <PageHeader
      :title="model.model_code"
      :sub="`${model.name ?? '—'} · ${catalog.vendorName(model.vendor_id)} · ${catalog.categoryName(model.category_id)}`"
    >
      <template #actions>
        <StatusBadge :status="model.status" />
        <button
          class="btn"
          :disabled="!canWrite"
          :title="canWrite ? undefined : '需要 editor 或 admin 角色'"
          @click="editModelOpen = true"
        >
          <AppIcon name="edit" :size="14" />编辑型号
        </button>
        <button class="btn" @click="activeTab = 'bundle'">
          <AppIcon name="layers" :size="14" />查看 Bundle
        </button>
        <button
          class="btn btn-primary"
          :disabled="!canWrite"
          :title="canWrite ? undefined : '需要 editor 或 admin 角色'"
          @click="versionCreateOpen = true"
        >
          <AppIcon name="plus" :size="14" />新建草稿版本
        </button>
      </template>
    </PageHeader>

    <div class="stat-grid">
      <div class="card stat-card">
        <div class="stat-label">最新已发布</div>
        <div class="stat-value">{{ latestPublished ? `@${latestPublished.revision}` : '—' }}</div>
        <div class="stat-foot">{{ latestPublished ? latestPublished.label ?? '未命名版本' : '尚无可消费版本' }}</div>
      </div>
      <div class="card stat-card">
        <div class="stat-label">版本数</div>
        <div class="stat-value">{{ versions.length }}</div>
        <div class="stat-foot">
          草稿 {{ versions.filter((version) => version.status === 'draft').length }} · 已退役
          {{ versions.filter((version) => version.status === 'retired').length }}
        </div>
      </div>
      <div class="card stat-card">
        <div class="stat-label">点位数</div>
        <div class="stat-value">{{ latestAny?.content.tags.length ?? 0 }}</div>
        <div class="stat-foot">{{ latestAny ? `@${latestAny.revision} 模板` : '暂无模板' }}</div>
      </div>
      <div class="card stat-card">
        <div class="stat-label">资料</div>
        <div class="stat-value">{{ documents.length }}</div>
        <div class="stat-foot">外链 + checksum</div>
      </div>
    </div>

    <AppTabs v-model="activeTab" :tabs="tabs" />

    <div v-if="activeTab === 'versions'">
      <div v-if="!sortedVersions.length" class="card">
        <EmptyState icon="layers" title="暂无版本" :sub="canWrite ? '新建草稿版本，录入点表与通讯档案。' : '等待编辑人员创建草稿版本。'" />
      </div>
      <div v-else class="card">
        <div v-for="version in sortedVersions" :key="version.revision" class="version-card" data-testid="version-row">
          <div class="version-rev">@{{ version.revision }}</div>
          <div style="flex: 1; min-width: 0">
            <div class="search-result-title">
              <strong>{{ version.label ?? '未命名版本' }}</strong>
              <StatusBadge :status="version.status" />
              <span v-if="version.hardware_rev" class="muted small">hw {{ version.hardware_rev }}</span>
            </div>
            <div class="muted" style="margin-top: 4px">
              {{ version.content.tags.length }} 个点位 · {{ version.content.params.length }} 个参数 ·
              {{ version.content.comm_profiles.length }} 个通讯档案
            </div>
            <div class="muted small" style="margin-top: 4px">
              {{ version.published_at ? `发布 ${formatTime(version.published_at)}` : `更新 ${formatTime(version.updated_at)}` }}
            </div>
            <div v-if="version.content_hash" style="margin-top: 6px">
              <button class="hash" type="button" title="复制完整 content_hash" @click="copyVersionHash(version.content_hash)">
                {{ shortHash(version.content_hash) }}
              </button>
            </div>
          </div>
          <button class="btn btn-sm" @click="router.push(`/models/${code}/versions/${version.revision}`)">
            查看<AppIcon name="chevron" :size="14" />
          </button>
        </div>
      </div>
    </div>

    <div v-else-if="activeTab === 'documents'">
      <div class="card">
        <div class="card-header">
          <div class="card-title">型号资料</div>
          <div class="card-actions">
            <button class="btn btn-sm" @click="router.push('/documents')">管理全部</button>
            <button
              class="btn btn-sm btn-primary"
              :disabled="!canWrite"
              :title="canWrite ? undefined : '需要 editor 或 admin 角色'"
              @click="openNewDocument"
            >
              <AppIcon name="plus" :size="14" />登记资料
            </button>
          </div>
        </div>
        <div v-if="!documents.length" class="card-body">
          <EmptyState icon="file" title="暂无资料引用" sub="登记说明书、接线图、协议文档等外链。" />
        </div>
        <div v-else class="table-wrap">
          <table class="data-table">
            <thead><tr><th>标题</th><th>类型</th><th>版本</th><th>语言</th><th>URI</th><th>操作</th></tr></thead>
            <tbody>
              <tr v-for="document in documents" :key="document.doc_id">
                <td><div>{{ document.title }}</div><div class="muted small mono">{{ document.doc_id }}</div></td>
                <td>{{ documentTypeLabel(document.doc_type) }}</td>
                <td class="mono">{{ document.version ?? '—' }}</td>
                <td>{{ document.lang ?? '—' }}</td>
                <td class="url-cell"><a :href="document.uri" :title="document.uri" target="_blank" rel="noreferrer">{{ document.uri }}</a></td>
                <td class="actions">
                  <button class="btn btn-sm" :disabled="!canWrite" @click="openEditDocument(document)">编辑</button>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
    </div>

    <div v-else-if="activeTab === 'profiles'" class="stack">
      <div class="card">
        <div class="card-header">
          <div>
            <div class="card-title">业务子集</div>
            <div class="card-sub">按行业 / 项目裁剪点位并附加扩展字段；发布后冻结。</div>
          </div>
          <div class="card-actions">
            <button
              class="btn btn-sm btn-primary"
              :disabled="!canWrite"
              :title="canWrite ? undefined : '需要 editor 或 admin 角色'"
              @click="openNewProfile"
            >
              <AppIcon name="plus" :size="14" />新建业务子集
            </button>
          </div>
        </div>
        <div v-if="!profiles.length" class="card-body">
          <EmptyState icon="layers" title="暂无业务子集" sub="业务子集用于按行业/项目裁剪点位并附加扩展字段。" />
        </div>
      </div>
      <div v-for="profile in profiles" :key="profile.profile_id" class="card">
        <div class="card-header">
          <div>
            <div class="card-title">{{ profile.name }}</div>
            <div class="card-sub mono">{{ profile.profile_id }}</div>
          </div>
          <div class="card-actions">
            <StatusBadge :status="profile.status" />
            <button v-if="profile.status === 'draft' && canWrite" class="btn btn-sm" @click="openEditProfile(profile)">编辑</button>
            <button v-if="profile.status === 'draft' && canPublish" class="btn btn-sm btn-primary" @click="publishProfile(profile)">发布</button>
            <button v-if="profile.status === 'draft' && canWrite" class="btn btn-sm btn-danger" @click="deleteProfile(profile)">删除</button>
          </div>
        </div>
        <div class="card-body">
          <dl class="kv">
            <dt>select</dt><dd class="mono">{{ profile.select.join(', ') || '—' }}</dd>
            <dt>extend</dt>
            <dd class="mono">
              {{ profile.extend.length ? profile.extend.map((field) => `${field.name}: ${field.data_type}${field.required ? ' *' : ''}`).join('; ') : '—' }}
            </dd>
            <dt>描述</dt><dd>{{ profile.desc ?? '—' }}</dd>
          </dl>
        </div>
      </div>
    </div>

    <div v-else-if="activeTab === 'identifiers'" class="stack">
      <div class="card">
        <div class="card-header"><div class="card-title">基础标识</div></div>
        <div class="card-body">
          <div class="meta-grid">
            <div class="meta-item"><div class="meta-label">model_code</div><div class="meta-value mono">{{ model.model_code }}</div></div>
            <div class="meta-item"><div class="meta-label">厂商型号</div><div class="meta-value mono">{{ model.model_no }}</div></div>
            <div class="meta-item"><div class="meta-label">厂商</div><div class="meta-value">{{ catalog.vendorName(model.vendor_id) }}</div></div>
            <div class="meta-item"><div class="meta-label">品类</div><div class="meta-value">{{ catalog.categoryName(model.category_id) }}</div></div>
            <div class="meta-item"><div class="meta-label">更新时间</div><div class="meta-value">{{ formatTime(model.updated_at) }}</div></div>
            <div class="meta-item"><div class="meta-label">描述</div><div class="meta-value">{{ model.desc ?? '—' }}</div></div>
          </div>
        </div>
      </div>
      <div class="card">
        <div class="card-header"><div class="card-title">候选键（identifiers）</div></div>
        <div v-if="!model.identifiers.length" class="card-body"><EmptyState icon="search" title="暂无候选键" sub="可编辑型号添加 GTIN、厂商型号或行业标准码。" /></div>
        <div v-else class="table-wrap">
          <table class="data-table">
            <thead><tr><th>scheme</th><th>issuer</th><th>value</th><th>note</th></tr></thead>
            <tbody>
              <tr v-for="(identifier, index) in model.identifiers" :key="index">
                <td>{{ identifier.scheme }}</td>
                <td>{{ identifier.issuer }}</td>
                <td class="mono">{{ identifier.value }}</td>
                <td class="muted">{{ identifier.note ?? '—' }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
      <div class="grid-2">
        <div class="card">
          <div class="card-header"><div class="card-title">别名</div></div>
          <div class="card-body">
            <div v-if="model.aliases.length" class="tag-list">
              <span v-for="alias in model.aliases" :key="alias" class="badge badge-info badge-plain">{{ alias }}</span>
            </div>
            <span v-else class="muted">—</span>
          </div>
        </div>
        <div class="card">
          <div class="card-header"><div class="card-title">OEM 等价</div></div>
          <div class="card-body">
            <div v-if="model.oem_equivalents.length" class="tag-list">
              <button
                v-for="equivalent in model.oem_equivalents"
                :key="equivalent"
                class="badge badge-info badge-plain link-btn"
                type="button"
                @click="router.push(`/models/${equivalent}`)"
              >
                {{ equivalent }}
              </button>
            </div>
            <span v-else class="muted">—</span>
          </div>
        </div>
      </div>
      <JsonViewer v-if="Object.keys(modelExtensions).length" :value="modelExtensions" label="扩展属性（x_*）" max-height="240px" />
    </div>

    <div v-else>
      <div v-if="!publishedVersions.length" class="card">
        <EmptyState icon="layers" title="尚无已发布版本" sub="发布版本后才能按投影编译 bundle。" />
      </div>
      <div v-else-if="!publishedProjections.length" class="card">
        <EmptyState icon="tag" title="没有已发布投影" sub="先到投影页创建并发布命名投影。" />
      </div>
      <BundlePreview v-else :projection="bundleProjection" :models="bundleModels" title="投影产物预览">
        <template #controls>
          <select v-model="bundleVersion" class="select" aria-label="选择版本">
            <option v-for="version in publishedVersions" :key="version.revision" :value="version.revision">
              @{{ version.revision }} · {{ version.label ?? '未命名' }}
            </option>
          </select>
          <select v-model="bundleProjection" class="select" aria-label="选择投影">
            <option v-for="projection in publishedProjections" :key="projectionKey(projection)" :value="projectionKey(projection)">
              {{ projectionKey(projection) }}
            </option>
          </select>
        </template>
      </BundlePreview>
    </div>

    <ModelFormModal :open="editModelOpen" :model="model" @close="editModelOpen = false" @saved="onModelSaved" />
    <VersionCreateModal
      :open="versionCreateOpen"
      :model-code="code"
      :versions="versions"
      @close="versionCreateOpen = false"
      @created="onVersionCreated"
    />
    <DocumentFormModal
      :open="documentModalOpen"
      :editing="editingDocument"
      :default-owner="{ owner_type: 'model', owner_id: code }"
      @close="documentModalOpen = false"
      @saved="onDocumentSaved"
    />
    <BusinessProfileFormModal
      :open="profileModalOpen"
      :model-code="code"
      :profile="editingProfile"
      @close="profileModalOpen = false"
      @saved="onProfileSaved"
    />
  </template>
</template>
