import { createRouter, createWebHistory } from 'vue-router'
import { useAuthStore } from '@/stores/auth'

const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/login', name: 'login', component: () => import('@/views/LoginView.vue'), meta: { public: true, title: '登录' } },
    { path: '/', redirect: '/overview' },
    { path: '/overview', name: 'overview', component: () => import('@/views/OverviewView.vue'), meta: { title: '总览' } },
    { path: '/locate', name: 'locate', component: () => import('@/views/LocateView.vue'), meta: { title: '定位型号' } },
    { path: '/models', name: 'models', component: () => import('@/views/ModelsView.vue'), meta: { title: '型号' } },
    { path: '/models/:code', name: 'model', component: () => import('@/views/ModelDetailView.vue'), props: true, meta: { title: '型号详情' } },
    { path: '/models/:code/versions/:rev', name: 'version', component: () => import('@/views/VersionDetailView.vue'), props: true, meta: { title: '版本详情' } },
    { path: '/vendors', name: 'vendors', component: () => import('@/views/VendorsView.vue'), meta: { title: '厂商' } },
    { path: '/categories', name: 'categories', component: () => import('@/views/CategoriesView.vue'), meta: { title: '品类' } },
    { path: '/projections', name: 'projections', component: () => import('@/views/ProjectionsView.vue'), meta: { title: '投影' } },
    { path: '/documents', name: 'documents', component: () => import('@/views/DocumentsView.vue'), meta: { title: '资料' } },
    { path: '/users', name: 'users', component: () => import('@/views/UsersView.vue'), meta: { title: '用户与权限' } },
    { path: '/audit', name: 'audit', component: () => import('@/views/AuditView.vue'), meta: { title: '审计' } },
    { path: '/:pathMatch(.*)*', name: 'not-found', component: () => import('@/views/NotFoundView.vue'), meta: { title: '页面不存在' } },
  ],
})

router.beforeEach(async (to) => {
  const auth = useAuthStore()
  if (to.meta.public) {
    if (to.path === '/login' && auth.isAuthenticated && auth.me) return { path: '/overview' }
    return true
  }
  if (!auth.isAuthenticated) {
    return { path: '/login', query: { redirect: to.fullPath } }
  }
  if (!auth.me) {
    await auth.bootstrap()
    if (!auth.me) {
      return { path: '/login', query: { redirect: to.fullPath, reason: 'bootstrap' } }
    }
  }
  return true
})

router.afterEach((to) => {
  const title = String(to.meta.title ?? '管理台')
  document.title = `${title} · Device Model Platform`
})

export default router
