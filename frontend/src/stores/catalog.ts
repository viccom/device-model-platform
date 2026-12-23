import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
import { api } from '@/api'
import type { Category, CategoryNode, DeviceModel, ListResponse, Projection, Vendor } from '@/api/types'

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

const PAGE_SIZE = 200
const MAX_PAGES = 5

async function loadAllPages<T>(
  fetchPage: (offset: number) => Promise<{ data: ListResponse<T> }>,
): Promise<{ items: T[]; truncated: boolean }> {
  const items: T[] = []
  for (let page = 0; page < MAX_PAGES; page += 1) {
    const { data } = await fetchPage(page * PAGE_SIZE)
    items.push(...data.items)
    if (data.items.length < PAGE_SIZE) return { items, truncated: false }
  }
  return { items, truncated: true }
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
  const vendorsTruncated = ref(false)
  const modelsTruncated = ref(false)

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
    const result = await loadAllPages((offset) => api.vendors.list({ limit: PAGE_SIZE, offset }))
    vendors.value = result.items
    vendorsTruncated.value = result.truncated
    vendorsLoaded.value = true
    return result.items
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
    const result = await loadAllPages((offset) => api.models.list({ limit: PAGE_SIZE, offset }))
    models.value = result.items
    modelsTruncated.value = result.truncated
    modelsLoaded.value = true
    return result.items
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
    vendorsTruncated,
    modelsTruncated,
    vendorName,
    categoryName,
    loadVendors,
    loadCategories,
    loadProjections,
    loadModels,
  }
})
