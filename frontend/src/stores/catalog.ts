import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { api } from '@/api'
import type { Category, CategoryNode, DeviceModel, Projection, Vendor } from '@/api/types'

export type CategoryOption = Category & { depth: number }

function flatten(nodes: CategoryNode[], depth = 0): CategoryOption[] {
  const result: CategoryOption[] = []
  for (const node of nodes) {
    const { children, ...category } = node
    result.push({ ...category, depth })
    result.push(...flatten(children ?? [], depth + 1))
  }
  return result
}

export function projectionKey(projection: Pick<Projection, 'name' | 'version'>): string {
  return `${projection.name}@${projection.version}`
}

export const useCatalogStore = defineStore('catalog', () => {
  const vendors = ref<Vendor[]>([])
  const categoryTree = ref<CategoryNode[]>([])
  const projections = ref<Projection[]>([])
  const models = ref<DeviceModel[]>([])
  const vendorsLoaded = ref(false)
  const categoriesLoaded = ref(false)
  const projectionsLoaded = ref(false)
  const modelsLoaded = ref(false)

  const categoryOptions = computed(() => flatten(categoryTree.value))
  const publishedProjections = computed(() => projections.value.filter((p) => p.status === 'published'))

  function vendorName(id: string): string {
    return vendors.value.find((vendor) => vendor.vendor_id === id)?.name ?? id
  }

  function categoryName(id: string): string {
    return categoryOptions.value.find((category) => category.category_id === id)?.name ?? id
  }

  async function loadVendors(force = false): Promise<Vendor[]> {
    if (vendorsLoaded.value && !force) return vendors.value
    const { data } = await api.vendors.list({ limit: 200 })
    vendors.value = data.items
    vendorsLoaded.value = true
    return vendors.value
  }

  async function loadCategories(force = false): Promise<CategoryOption[]> {
    if (categoriesLoaded.value && !force) return categoryOptions.value
    const { data } = await api.categories.list()
    categoryTree.value = data.items
    categoriesLoaded.value = true
    return categoryOptions.value
  }

  async function loadProjections(force = false): Promise<Projection[]> {
    if (projectionsLoaded.value && !force) return projections.value
    const { data } = await api.projections.list()
    projections.value = data.items
    projectionsLoaded.value = true
    return projections.value
  }

  async function loadModels(force = false): Promise<DeviceModel[]> {
    if (modelsLoaded.value && !force) return models.value
    const { data } = await api.models.list({ limit: 200 })
    models.value = data.items
    modelsLoaded.value = true
    return models.value
  }

  async function refreshAll(): Promise<void> {
    await Promise.all([loadVendors(true), loadCategories(true), loadProjections(true)])
  }

  return {
    vendors,
    categoryTree,
    categoryOptions,
    projections,
    publishedProjections,
    models,
    vendorsLoaded,
    categoriesLoaded,
    projectionsLoaded,
    modelsLoaded,
    vendorName,
    categoryName,
    loadVendors,
    loadCategories,
    loadProjections,
    loadModels,
    refreshAll,
  }
})
