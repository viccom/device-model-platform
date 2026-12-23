<script setup lang="ts">
import { ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import AppIcon from '@/components/AppIcon.vue'
import EmptyState from '@/components/EmptyState.vue'
import PageHeader from '@/components/PageHeader.vue'
import StatusBadge from '@/components/StatusBadge.vue'
import { api } from '@/api'
import type { SearchResponse } from '@/api/types'
import { apiErrorText } from '@/utils/errors'

const MATCH_LABELS: Record<string, string> = {
  model_code: '型号编码',
  model_no: '厂商型号',
  identifier: '标准码 / 候选键',
  alias: '别名',
  oem: 'OEM 等价',
  name: '名称 / 描述',
}

const route = useRoute()
const router = useRouter()
const query = ref(typeof route.query.q === 'string' ? route.query.q : '')
const result = ref<SearchResponse | null>(null)
const loading = ref(false)
const searched = ref(false)
const error = ref<string | null>(null)
let requestSeq = 0

async function search(value = query.value) {
  const text = value.trim()
  if (!text) {
    result.value = null
    searched.value = false
    error.value = null
    return
  }
  const seq = ++requestSeq
  loading.value = true
  error.value = null
  searched.value = true
  try {
    const response = await api.search({ q: text, limit: 50 })
    if (seq !== requestSeq) return
    result.value = response.data
  } catch (err) {
    if (seq !== requestSeq) return
    result.value = null
    error.value = apiErrorText(err)
  } finally {
    if (seq === requestSeq) loading.value = false
  }
  if (route.query.q !== text) void router.replace({ path: '/locate', query: { q: text } })
}

function chooseSample(sample: string) {
  query.value = sample
  void search(sample)
}

function openModel(code: string) {
  void router.push(`/models/${encodeURIComponent(code)}`)
}

watch(
  () => route.query.q,
  (value) => {
    const next = typeof value === 'string' ? value : ''
    if (next === query.value) return
    query.value = next
    if (next) void search(next)
  },
)

if (query.value) void search(query.value)
</script>

<template>
  <PageHeader title="定位型号" sub="多候选键检索：精确候选键优先，无命中时回退名称/描述模糊匹配。">
    <template #actions>
      <button class="btn" @click="router.push('/models')"><AppIcon name="box" :size="15" />浏览全部型号</button>
    </template>
  </PageHeader>

  <div class="card" style="margin-bottom: 16px">
    <div class="card-body">
      <form class="search-row" @submit.prevent="search()">
        <input
          v-model="query"
          class="input input-lg"
          placeholder="型号编码 / 厂商型号 / 标准码 / 别名 / OEM 等价"
          aria-label="检索型号"
          data-testid="locate-input"
        />
        <button class="btn btn-primary" type="submit" :disabled="loading">
          <AppIcon name="search" :size="15" />{{ loading ? '检索中…' : '检索' }}
        </button>
      </form>
      <div class="search-row" style="margin-top: 10px">
        <span class="muted">示例：</span>
        <button class="chip" type="button" @click="chooseSample('dtz341')">dtz341</button>
        <button class="chip" type="button" @click="chooseSample('6951234567890')">6951234567890</button>
        <button class="chip" type="button" @click="chooseSample('电表')">电表</button>
        <button class="chip" type="button" @click="chooseSample('xyz')">xyz</button>
      </div>
    </div>
  </div>

  <div v-if="loading" class="card">
    <div class="loading-block" aria-label="正在检索">
      <div class="skeleton" style="width: 36%" />
      <div class="skeleton" style="width: 72%" />
      <div class="skeleton" style="width: 58%" />
    </div>
  </div>
  <div v-else-if="error" class="banner error" role="alert">
    <AppIcon name="alert" :size="16" />{{ error }}
    <button class="btn btn-sm banner-action" @click="search()">重试</button>
  </div>
  <div v-else-if="!searched" class="card">
    <EmptyState
      icon="search"
      title="输入一个候选键开始定位"
      sub="支持 model_code、厂商型号（model_no）、GTIN/行业标识、别名与 OEM 等价。"
    />
  </div>
  <template v-else-if="result">
    <div v-if="result.status === 'none'" class="banner warning" role="status">
      <AppIcon name="alert" :size="16" />未命中任何型号。请检查候选键，或联系管理员建档。
    </div>
    <div v-else-if="result.status === 'unique'" class="banner info" role="status">
      <AppIcon name="check" :size="16" />唯一命中，可直接打开型号档案。
    </div>
    <div v-else class="banner warning" role="status">
      <AppIcon name="alert" :size="16" />多候选（{{ result.candidates.length }} 条），请按厂商/型号编码人工确认。
    </div>

    <div v-if="result.status === 'none'" class="card">
      <EmptyState icon="box" title="没有匹配结果" :sub="`搜索：${query}`" />
    </div>
    <div v-else class="card">
      <div
        v-for="candidate in result.candidates"
        :key="candidate.model_code"
        class="search-result-card"
        data-testid="locate-result"
      >
        <div class="version-rev"><AppIcon name="box" :size="18" /></div>
        <div class="search-result-main">
          <div class="search-result-title">
            <span class="mono">{{ candidate.model_code }}</span>
            <StatusBadge :status="candidate.status" />
          </div>
          <div class="search-result-meta">
            {{ candidate.name ?? '—' }} · {{ candidate.vendor_name }} · {{ candidate.model_no }}
          </div>
          <div class="search-result-meta">
            命中：{{ MATCH_LABELS[candidate.matched_on] ?? candidate.matched_on }} ·
            <span class="score">score {{ candidate.score.toFixed(2) }}</span> ·
            <template v-if="candidate.latest_published_revision != null">
              最新发布 <span class="mono">@{{ candidate.latest_published_revision }}</span>
            </template>
            <template v-else>尚无已发布版本</template>
          </div>
        </div>
        <button class="btn btn-primary" @click="openModel(candidate.model_code)">
          打开型号<AppIcon name="chevron" :size="14" />
        </button>
      </div>
    </div>
  </template>
</template>
