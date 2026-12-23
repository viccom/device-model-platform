<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import AppIcon from '@/components/AppIcon.vue'
import AppTabs from '@/components/AppTabs.vue'
import BaseModal from '@/components/BaseModal.vue'
import EmptyState from '@/components/EmptyState.vue'
import JsonViewer from '@/components/JsonViewer.vue'
import PageHeader from '@/components/PageHeader.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import { api } from '@/api'
import type { DeviceModel, ModelVersion, TagTemplate, VersionContent } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { useToastStore } from '@/stores/toast'
import { useUiStore } from '@/stores/ui'
import { copyText } from '@/utils/clipboard'
import { apiErrorText, fieldErrorMap } from '@/utils/errors'
import { formatTime, prettyJson, shortHash } from '@/utils/format'

const props = defineProps<{ code: string; rev: string }>()
const router = useRouter()
const auth = useAuthStore()
const toast = useToastStore()
const ui = useUiStore()

const model = ref<DeviceModel | null>(null)
const version = ref<ModelVersion | null>(null)
const etag = ref<string | null>(null)
const loading = ref(true)
const error = ref<string | null>(null)
const activeTab = ref('tags')
const editOpen = ref(false)
const editSubmitting = ref(false)
const editError = ref<string | null>(null)
const editErrors = ref<Record<string, string>>({})
const publishResult = ref<string | null>(null)
const editForm = reactive({
  label: '',
  hardware_rev: '',
  firmware_range: '',
  breaking: false,
  compatNotes: '',
  contentText: '{}',
})
let loadSeq = 0

const revision = computed(() => Number(props.rev))
const content = computed<VersionContent>(() => version.value?.content ?? { params: [], tags: [], comm_profiles: [] })
const tabs = computed(() => [
  { id: 'tags', label: `点表 ${content.value.tags.length}` },
  { id: 'params', label: `参数 ${content.value.params.length}` },
  { id: 'comm', label: `通讯档案 ${content.value.comm_profiles.length}` },
  { id: 'json', label: 'JSON' },
])
const canEditDraft = computed(() => version.value?.status === 'draft' && auth.can('editor'))
const canDeleteDraft = computed(() => version.value?.status === 'draft' && auth.can('editor'))
const canPublish = computed(() => version.value?.status === 'draft' && auth.can('admin'))
const canRetire = computed(() => version.value?.status === 'published' && auth.can('admin'))

function editDisabledReason(): string | undefined {
  if (!auth.can('editor')) return '需要 editor 或 admin 角色'
  if (version.value?.status !== 'draft') return '只有草稿版本可以编辑'
  return undefined
}

function publishDisabledReason(): string | undefined {
  if (!auth.can('admin')) return '需要 admin 角色'
  if (version.value?.status !== 'draft') return '只有草稿版本可以发布'
  return undefined
}

function retireDisabledReason(): string | undefined {
  if (!auth.can('admin')) return '需要 admin 角色'
  if (version.value?.status !== 'published') return '只有已发布版本可以退役'
  return undefined
}

function deleteDisabledReason(): string | undefined {
  if (!auth.can('editor')) return '需要 editor 或 admin 角色'
  if (version.value?.status !== 'draft') return '只有草稿版本可以删除'
  return undefined
}

function serialSummary(serial: { baud: number; data_bits: number; stop_bits: number; parity: string } | null): string {
  if (!serial) return '—'
  const parity = serial.parity === 'none' ? 'N' : serial.parity === 'even' ? 'E' : serial.parity === 'odd' ? 'O' : serial.parity
  return `${serial.baud} ${serial.data_bits}${parity}${serial.stop_bits}`
}

function mapSummary(values: Record<string, string>): string {
  const entries = Object.entries(values)
  return entries.length ? entries.map(([key, value]) => `${key}=${value}`).join(', ') : '—'
}

function propsLabel(tag: TagTemplate): string {
  const parts: string[] = []
  if (tag.props.history) parts.push('history')
  if (tag.props.deadband != null) parts.push(`deadband ${tag.props.deadband}`)
  return parts.length ? parts.join(' / ') : '—'
}

function tagExtensions(tag: TagTemplate): string {
  const entries = Object.entries(tag).filter(([key]) => key.startsWith('x_'))
  if (!entries.length) return '—'
  return entries
    .map(([key, value]) => `${key}=${typeof value === 'string' ? value : JSON.stringify(value)}`)
    .join('; ')
}

async function load(clearResult = false) {
  if (clearResult) publishResult.value = null
  const seq = ++loadSeq
  if (!Number.isInteger(revision.value) || revision.value < 1) {
    loading.value = false
    error.value = '无效的修订号'
    return
  }
  loading.value = true
  error.value = null
  try {
    const [versionRes, modelRes] = await Promise.all([
      api.versions.get(props.code, revision.value),
      api.models.get(props.code),
    ])
    if (seq !== loadSeq) return
    version.value = versionRes.data
    etag.value = versionRes.etag
    model.value = modelRes.data
  } catch (err) {
    if (seq !== loadSeq) return
    version.value = null
    error.value = apiErrorText(err)
  } finally {
    if (seq === loadSeq) loading.value = false
  }
}

function openEdit() {
  if (!version.value) return
  editForm.label = version.value.label ?? ''
  editForm.hardware_rev = version.value.hardware_rev ?? ''
  editForm.firmware_range = version.value.firmware_range ?? ''
  editForm.breaking = version.value.compat?.breaking ?? false
  editForm.compatNotes = version.value.compat?.notes ?? ''
  editForm.contentText = prettyJson(version.value.content)
  editError.value = null
  editErrors.value = {}
  editOpen.value = true
}

async function saveDraft() {
  if (!version.value || editSubmitting.value) return
  let parsedContent: VersionContent
  try {
    const parsed: unknown = JSON.parse(editForm.contentText)
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
      throw new Error('content 必须是 JSON 对象')
    }
    parsedContent = parsed as VersionContent
  } catch (err) {
    editError.value = `content JSON 解析失败：${err instanceof Error ? err.message : String(err)}`
    return
  }
  editSubmitting.value = true
  editError.value = null
  editErrors.value = {}
  try {
    const response = await api.versions.patch(
      props.code,
      revision.value,
      {
        label: editForm.label.trim() || null,
        hardware_rev: editForm.hardware_rev.trim() || null,
        firmware_range: editForm.firmware_range.trim() || null,
        compat:
          editForm.breaking || editForm.compatNotes.trim()
            ? { breaking: editForm.breaking, notes: editForm.compatNotes.trim() }
            : null,
        content: parsedContent,
      },
      etag.value,
    )
    version.value = response.data
    etag.value = response.etag
    editOpen.value = false
    toast.success('草稿已保存')
  } catch (err) {
    editErrors.value = fieldErrorMap(err)
    editError.value = apiErrorText(err)
  } finally {
    editSubmitting.value = false
  }
}

async function publish() {
  if (!version.value) return
  const confirmed = await ui.confirm({
    title: '发布版本',
    message: `发布 ${props.code}@${revision.value} 后内容将冻结并生成 content_hash。现有设备仍 pin 原版本，不会自动升级。`,
    confirmText: '发布',
  })
  if (!confirmed) return
  try {
    const response = await api.versions.publish(props.code, revision.value)
    publishResult.value = response.data.content_hash
    toast.success('版本已发布并冻结')
    await load()
  } catch (err) {
    toast.error(apiErrorText(err))
  }
}

async function retire() {
  if (!version.value) return
  const confirmed = await ui.confirm({
    title: '退役版本',
    message: `退役 ${props.code}@${revision.value} 后，平台默认不再分发该版本；已同步到边缘的记录由消费方按引用决定去留。`,
    confirmText: '退役',
    danger: true,
  })
  if (!confirmed) return
  try {
    await api.versions.retire(props.code, revision.value)
    toast.success('版本已退役')
    await load()
  } catch (err) {
    toast.error(apiErrorText(err))
  }
}

async function deleteDraft() {
  if (!version.value) return
  const confirmed = await ui.confirm({
    title: '删除草稿版本',
    message: `确定删除草稿 ${props.code}@${revision.value}？此操作不可撤销。`,
    confirmText: '删除',
    danger: true,
  })
  if (!confirmed) return
  try {
    await api.versions.delete(props.code, revision.value, etag.value)
    toast.success('草稿版本已删除')
    await router.push(`/models/${encodeURIComponent(props.code)}`)
  } catch (err) {
    toast.error(apiErrorText(err))
  }
}

async function copyHash() {
  const hash = version.value?.content_hash
  if (!hash) {
    toast.info('发布后才会生成 content_hash')
    return
  }
  const ok = await copyText(hash)
  if (ok) toast.success('content_hash 已复制')
  else toast.error('复制失败，请手动选择')
}

async function copyPublishedHash() {
  if (!publishResult.value) return
  const ok = await copyText(publishResult.value)
  if (ok) toast.success('content_hash 已复制')
  else toast.error('复制失败，请手动选择')
}

watch(
  () => [props.code, props.rev],
  () => void load(true),
  { immediate: true },
)
</script>

<template>
  <div class="crumb">
    <button type="button" @click="router.push('/models')">型号</button>
    <AppIcon name="chevron" :size="12" />
    <button type="button" class="mono" @click="router.push(`/models/${code}`)">{{ code }}</button>
    <AppIcon name="chevron" :size="12" />
    <span class="mono">@{{ rev }}</span>
  </div>

  <div v-if="loading" class="stack">
    <div class="card card-body"><div class="skeleton" style="width: 32%" /><div class="skeleton" style="width: 58%; margin-top: 12px" /></div>
    <div class="meta-grid">
      <div v-for="index in 6" :key="index" class="meta-item"><div class="skeleton" style="width: 50%" /><div class="skeleton" style="width: 78%; margin-top: 10px" /></div>
    </div>
  </div>

  <div v-else-if="error || !version">
    <div class="banner error" role="alert">
      <AppIcon name="alert" :size="16" />{{ error ?? '版本不存在' }}
      <button class="btn btn-sm banner-action" @click="router.push(`/models/${code}`)">返回型号</button>
    </div>
    <button class="btn" @click="load()">重试</button>
  </div>

  <template v-else>
    <PageHeader
      :title="`${code}@${revision}`"
      :sub="`${version.label ?? '未命名版本'} · ${model?.model_no ?? ''} · ${model?.name ?? ''}`"
    >
      <template #actions>
        <StatusBadge :status="version.status" />
        <button class="btn" @click="copyHash"><AppIcon name="copy" :size="14" />复制 hash</button>
        <button
          class="btn"
          :disabled="!canEditDraft"
          :title="editDisabledReason()"
          @click="openEdit"
        >
          <AppIcon name="edit" :size="14" />编辑草稿
        </button>
        <button
          class="btn btn-danger"
          :disabled="!canDeleteDraft"
          :title="deleteDisabledReason()"
          @click="deleteDraft"
        >
          <AppIcon name="trash" :size="14" />删除草稿
        </button>
        <button
          class="btn btn-primary"
          :disabled="!canPublish"
          :title="publishDisabledReason()"
          @click="publish"
        >
          <AppIcon name="check" :size="14" />发布版本
        </button>
        <button
          class="btn btn-danger"
          :disabled="!canRetire"
          :title="retireDisabledReason()"
          @click="retire"
        >
          退役
        </button>
      </template>
    </PageHeader>

    <div v-if="publishResult" class="banner info" role="status">
      <AppIcon name="check" :size="16" />版本已发布，content_hash：
      <span class="mono">{{ shortHash(publishResult) }}</span>
      <button class="btn btn-sm banner-action" @click="copyPublishedHash">
        <AppIcon name="copy" :size="14" />复制
      </button>
    </div>
    <div v-if="version.status !== 'draft'" class="banner info">
      <AppIcon name="lock" :size="16" />{{ version.status === 'published' ? '已发布' : '已退役' }}版本只读；如需变更请新建 revision。
    </div>
    <div v-if="version.status === 'draft' && !auth.can('admin')" class="banner warning">
      <AppIcon name="shield" :size="16" />当前角色为 {{ auth.role }}：{{ auth.can('editor') ? '可编辑草稿，' : '' }}发布/退役需要 admin。
    </div>

    <div class="meta-grid" style="margin-bottom: 14px">
      <div class="meta-item"><div class="meta-label">修订</div><div class="meta-value mono">revision {{ version.revision }}</div></div>
      <div class="meta-item"><div class="meta-label">硬件 rev</div><div class="meta-value mono">{{ version.hardware_rev ?? '—' }}</div></div>
      <div class="meta-item"><div class="meta-label">固件范围</div><div class="meta-value mono">{{ version.firmware_range ?? '—' }}</div></div>
      <div class="meta-item"><div class="meta-label">发布时间</div><div class="meta-value">{{ formatTime(version.published_at) }}</div></div>
      <div class="meta-item"><div class="meta-label">更新时间</div><div class="meta-value">{{ formatTime(version.updated_at) }}</div></div>
      <div class="meta-item">
        <div class="meta-label">content_hash</div>
        <div class="meta-value mono truncate" :title="version.content_hash ?? ''">{{ version.content_hash ? shortHash(version.content_hash) : '发布后生成' }}</div>
      </div>
    </div>

    <div v-if="version.compat" class="banner" :class="version.compat.breaking ? 'warning' : 'info'">
      <AppIcon name="alert" :size="16" />
      <span><strong>{{ version.compat.breaking ? '破坏性变更' : '兼容性说明' }}</strong>：{{ version.compat.notes || '—' }}</span>
    </div>

    <AppTabs v-model="activeTab" :tabs="tabs" />

    <div v-if="activeTab === 'tags'">
      <div v-if="!content.tags.length" class="card"><EmptyState icon="tag" title="暂无点位" sub="编辑草稿补充点表。" /></div>
      <div v-else class="card">
        <div class="table-wrap">
          <table class="data-table">
            <thead><tr><th>点位</th><th>semantic</th><th>类型</th><th>单位</th><th>读写</th><th>地址模板</th><th>props</th><th>描述</th><th>扩展</th></tr></thead>
            <tbody>
              <tr v-for="tag in content.tags" :key="tag.name">
                <td class="mono">{{ tag.name }}</td>
                <td class="mono">{{ tag.semantic ?? '—' }}</td>
                <td>{{ tag.data_type }}</td>
                <td>{{ tag.unit ?? '—' }}</td>
                <td>{{ tag.rw }}</td>
                <td class="mono">{{ tag.addr_template ?? '—' }}</td>
                <td class="muted">{{ propsLabel(tag) }}</td>
                <td class="muted">{{ tag.desc ?? '—' }}</td>
                <td class="mono muted">{{ tagExtensions(tag) }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
    </div>

    <div v-else-if="activeTab === 'params'">
      <div v-if="!content.params.length" class="card"><EmptyState icon="layers" title="暂无参数" sub="地址模板使用的参数会列在这里。" /></div>
      <div v-else class="card">
        <div class="table-wrap">
          <table class="data-table">
            <thead><tr><th>参数</th><th>必填</th><th>示例</th><th>说明</th></tr></thead>
            <tbody>
              <tr v-for="param in content.params" :key="param.name">
                <td class="mono">{{ param.name }}</td>
                <td>{{ param.required ? '是' : '否' }}</td>
                <td class="mono">{{ param.example ?? '—' }}</td>
                <td class="muted">{{ param.desc ?? '—' }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
    </div>

    <div v-else-if="activeTab === 'comm'">
      <div v-if="!content.comm_profiles.length" class="card"><EmptyState icon="activity" title="该版本没有通讯档案" sub="可在草稿中补充 Modbus / OPC UA / S7 等通讯描述。" /></div>
      <div v-else class="card">
        <div class="table-wrap">
          <table class="data-table">
            <thead><tr><th>profile_id</th><th>协议</th><th>传输</th><th>串口</th><th>寻址</th><th>默认参数</th><th>能力</th><th>说明</th></tr></thead>
            <tbody>
              <tr v-for="profile in content.comm_profiles" :key="profile.profile_id">
                <td class="mono">{{ profile.profile_id }}</td>
                <td>{{ profile.protocol }}</td>
                <td>{{ profile.transport }}</td>
                <td class="mono">{{ serialSummary(profile.serial) }}</td>
                <td class="mono">{{ mapSummary(profile.addressing) }}</td>
                <td class="mono">{{ mapSummary(profile.defaults) }}</td>
                <td>{{ profile.capabilities.join(', ') || '—' }}</td>
                <td class="muted">{{ profile.desc ?? '—' }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>
    </div>

    <JsonViewer
      v-else
      :value="version"
      label="版本 JSON"
      max-height="600px"
      :download-name="`${code}@${revision}.json`"
    />

    <BaseModal :open="editOpen" title="编辑草稿版本" size="lg" @close="editOpen = false">
      <div v-if="editError" class="banner error" role="alert">{{ editError }}</div>
      <form class="form-grid" @submit.prevent="saveDraft">
        <div class="field">
          <label class="field-label" for="edit-label">标签</label>
          <input id="edit-label" v-model="editForm.label" class="input" placeholder="如 2027 年款" />
        </div>
        <div class="field">
          <label class="field-label" for="edit-hw">硬件 rev</label>
          <input id="edit-hw" v-model="editForm.hardware_rev" class="input mono" placeholder="如 C" />
        </div>
        <div class="field">
          <label class="field-label" for="edit-fw">固件范围</label>
          <input id="edit-fw" v-model="editForm.firmware_range" class="input mono" placeholder="如 >=2.1" />
        </div>
        <div class="field checkbox-row" style="align-self: end">
          <input id="edit-breaking" v-model="editForm.breaking" type="checkbox" />
          <label for="edit-breaking">破坏性变更</label>
        </div>
        <div class="field span-2">
          <label class="field-label" for="edit-notes">兼容说明</label>
          <input id="edit-notes" v-model="editForm.compatNotes" class="input" placeholder="升级注意事项（可选）" />
        </div>
        <div class="field span-2">
          <label class="field-label" for="edit-content">content JSON（params / tags / comm_profiles）</label>
          <textarea id="edit-content" v-model="editForm.contentText" class="textarea" style="min-height: 320px" spellcheck="false" />
          <div v-if="editErrors.content" class="field-error">{{ editErrors.content }}</div>
          <div v-else class="field-hint">保存前仅做 JSON 语法校验；发布时服务端执行完整领域与协议地址校验。</div>
        </div>
      </form>
      <template #footer>
        <button class="btn" type="button" :disabled="editSubmitting" @click="editOpen = false">取消</button>
        <button class="btn btn-primary" type="button" :disabled="editSubmitting" @click="saveDraft">
          {{ editSubmitting ? '保存中…' : '保存草稿' }}
        </button>
      </template>
    </BaseModal>
  </template>
</template>
