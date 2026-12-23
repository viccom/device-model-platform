<script setup lang="ts">
import { computed, nextTick, ref, toRef, watch } from 'vue'
import { useRouter } from 'vue-router'
import AppIcon from './AppIcon.vue'
import { useAuthStore } from '@/stores/auth'
import { useCatalogStore } from '@/stores/catalog'
import { useUiStore } from '@/stores/ui'
import { useFocusTrap } from '@/composables/useFocusTrap'

interface PaletteItem {
  kind: 'page' | 'model'
  id: string
  title: string
  sub: string
  icon: string
  to: string
}

const ui = useUiStore()
const auth = useAuthStore()
const catalog = useCatalogStore()
const router = useRouter()

const query = ref('')
const index = ref(0)
const inputRef = ref<HTMLInputElement | null>(null)
const rootRef = ref<HTMLElement | null>(null)
const itemRefs = ref<HTMLElement[]>([])
const openRef = toRef(ui, 'paletteOpen')

useFocusTrap(openRef, rootRef, {
  onEscape: () => ui.closePalette(),
  initialFocus: () => inputRef.value,
})

const pages = computed<PaletteItem[]>(() => {
  const base: PaletteItem[] = [
    { kind: 'page', id: 'overview', title: '总览', sub: '页面', icon: 'dashboard', to: '/overview' },
    { kind: 'page', id: 'locate', title: '定位型号', sub: '页面', icon: 'search', to: '/locate' },
    { kind: 'page', id: 'models', title: '型号', sub: '页面', icon: 'box', to: '/models' },
    { kind: 'page', id: 'vendors', title: '厂商', sub: '页面', icon: 'vendor', to: '/vendors' },
    { kind: 'page', id: 'categories', title: '品类', sub: '页面', icon: 'tag', to: '/categories' },
    { kind: 'page', id: 'projections', title: '投影', sub: '页面', icon: 'layers', to: '/projections' },
    { kind: 'page', id: 'documents', title: '资料', sub: '页面', icon: 'file', to: '/documents' },
  ]
  if (auth.can('admin')) {
    base.push(
      { kind: 'page', id: 'users', title: '用户与权限', sub: '页面', icon: 'users', to: '/users' },
      { kind: 'page', id: 'audit', title: '审计', sub: '页面', icon: 'activity', to: '/audit' },
    )
  }
  return base
})

const items = computed<PaletteItem[]>(() => {
  const q = query.value.trim().toLowerCase()
  const matchedPages = pages.value.filter(
    (page) => !q || page.title.toLowerCase().includes(q) || page.id.includes(q),
  )
  const matchedModels = catalog.models
    .filter((model) => {
      if (!q) return true
      const haystack = `${model.model_code} ${model.model_no} ${model.name ?? ''} ${model.vendor_id}`.toLowerCase()
      return haystack.includes(q)
    })
    .slice(0, 20)
    .map<PaletteItem>((model) => ({
      kind: 'model',
      id: model.model_code,
      title: model.model_code,
      sub: `${model.name ?? '—'} · ${model.model_no}`,
      icon: 'box',
      to: `/models/${model.model_code}`,
    }))
  return [...matchedPages, ...matchedModels]
})

watch(
  () => ui.paletteOpen,
  async (open) => {
    if (!open) return
    query.value = ''
    index.value = 0
    void catalog.loadModels().catch(() => {})
    await nextTick()
    inputRef.value?.focus()
  },
)

watch(items, () => {
  if (index.value >= items.value.length) index.value = Math.max(0, items.value.length - 1)
})

watch(index, async (value) => {
  await nextTick()
  const element = itemRefs.value[value]
  if (element && typeof element.scrollIntoView === 'function') {
    element.scrollIntoView({ block: 'nearest' })
  }
})

function choose(item: PaletteItem | undefined) {
  if (!item) return
  ui.closePalette()
  void router.push(item.to)
}

function onKeydown(event: KeyboardEvent) {
  const list = items.value
  if (event.key === 'ArrowDown') {
    event.preventDefault()
    if (list.length) index.value = (index.value + 1) % list.length
  } else if (event.key === 'ArrowUp') {
    event.preventDefault()
    if (list.length) index.value = (index.value - 1 + list.length) % list.length
  } else if (event.key === 'Enter') {
    event.preventDefault()
    choose(list[index.value])
  }
}
</script>

<template>
  <div v-if="ui.paletteOpen" class="palette-backdrop" role="presentation" @click.self="ui.closePalette()">
    <div ref="rootRef" class="palette" role="dialog" aria-modal="true" aria-label="命令面板">
      <input
        ref="inputRef"
        v-model="query"
        class="palette-input"
        placeholder="搜索型号、页面或操作…"
        aria-label="命令面板搜索"
        aria-controls="palette-list"
        :aria-expanded="ui.paletteOpen"
        :aria-activedescendant="items[index] ? `palette-option-${index}` : undefined"
        @keydown="onKeydown"
      />
      <div id="palette-list" class="palette-list" role="listbox">
        <div
          v-for="(item, idx) in items"
          :key="`${item.kind}:${item.id}`"
          :id="`palette-option-${idx}`"
          class="palette-item"
          :class="{ selected: idx === index }"
          role="option"
          :aria-selected="idx === index"
          ref="itemRefs"
          @mouseenter="index = idx"
          @click="choose(item)"
        >
          <AppIcon :name="item.icon" :size="16" />
          <div>
            <div>{{ item.title }}</div>
            <div class="muted small">{{ item.sub }}</div>
          </div>
          <span class="kbd">{{ item.kind === 'model' ? '打开型号' : '跳转' }}</span>
        </div>
        <div v-if="!items.length" class="empty-state">没有匹配项</div>
      </div>
      <div class="palette-foot">
        <span>↑↓ 选择</span><span>Enter 打开</span><span>Esc 关闭</span>
      </div>
    </div>
  </div>
</template>
