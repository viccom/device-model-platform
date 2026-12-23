<script setup lang="ts">
import { computed, onMounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import AppIcon from './AppIcon.vue'
import { useAuthStore } from '@/stores/auth'
import { useCatalogStore } from '@/stores/catalog'

interface NavItem {
  id: string
  label: string
  icon: string
  to: string
  admin?: boolean
  count?: string | number | null
}

const route = useRoute()
const router = useRouter()
const auth = useAuthStore()
const catalog = useCatalogStore()

const groups = computed(() => [
  {
    label: '工作台',
    items: [
      { id: 'overview', label: '总览', icon: 'dashboard', to: '/overview' },
      { id: 'locate', label: '定位型号', icon: 'search', to: '/locate' },
    ] as NavItem[],
  },
  {
    label: '目录',
    items: [
      { id: 'models', label: '型号', icon: 'box', to: '/models', count: catalog.modelsLoaded ? `${catalog.models.length}${catalog.modelsTruncated ? '+' : ''}` : null },
      { id: 'vendors', label: '厂商', icon: 'vendor', to: '/vendors', count: catalog.vendorsLoaded ? `${catalog.vendors.length}${catalog.vendorsTruncated ? '+' : ''}` : null },
      { id: 'categories', label: '品类', icon: 'tag', to: '/categories', count: catalog.categoriesLoaded ? catalog.categoryOptions.length : null },
      { id: 'projections', label: '投影', icon: 'layers', to: '/projections', count: catalog.projectionsLoaded ? catalog.projections.length : null },
      { id: 'documents', label: '资料', icon: 'file', to: '/documents' },
    ] as NavItem[],
  },
  {
    label: '治理',
    items: [
      { id: 'users', label: '用户与权限', icon: 'users', to: '/users', admin: true },
      { id: 'audit', label: '审计', icon: 'activity', to: '/audit', admin: true },
    ] as NavItem[],
  },
])

function isActive(id: string): boolean {
  if (id === 'models') return route.path.startsWith('/models')
  return route.path.startsWith(`/${id}`)
}

function go(to: string) {
  void router.push(to)
}

onMounted(() => {
  void Promise.allSettled([
    catalog.loadVendors(),
    catalog.loadCategories(),
    catalog.loadProjections(),
    catalog.loadModels(),
  ])
})
</script>

<template>
  <aside class="sidebar">
    <div class="brand">
      <div class="brand-mark">DMP</div>
      <div class="brand-text">
        <div class="brand-title">Device Model Platform</div>
        <div class="brand-sub"><span class="env-dot" />管理台</div>
      </div>
    </div>
    <nav class="nav" aria-label="主导航">
      <template v-for="group in groups" :key="group.label">
        <div class="nav-section">{{ group.label }}</div>
        <button
          v-for="item in group.items"
          :key="item.id"
          class="nav-item"
          :class="{ active: isActive(item.id) }"
          :aria-current="isActive(item.id) ? 'page' : undefined"
          :aria-label="item.label"
          :title="item.label"
          :data-nav="item.id"
          @click="go(item.to)"
        >
          <AppIcon :name="item.icon" :size="16" />
          <span class="label">{{ item.label }}</span>
          <span v-if="item.admin && !auth.can('admin')" class="lock" title="需要 admin 角色"><AppIcon name="lock" :size="12" /></span>
          <span v-else-if="item.count != null" class="count">{{ item.count }}</span>
        </button>
      </template>
    </nav>
    <div class="sidebar-footer">
      <div>角色：<strong>{{ auth.role }}</strong></div>
      <div>协议：REST /api/v1</div>
      <div>版本：v0.1.0</div>
    </div>
  </aside>
</template>
