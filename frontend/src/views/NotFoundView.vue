<script setup lang="ts">
import { useRouter } from 'vue-router'
import AppIcon from '@/components/AppIcon.vue'
import EmptyState from '@/components/EmptyState.vue'
import PageHeader from '@/components/PageHeader.vue'

const router = useRouter()
</script>

<template>
  <PageHeader title="页面不存在" sub="你访问的地址不在管理台路由内。">
    <template #actions>
      <button class="btn btn-primary" @click="router.push('/overview')">
        <AppIcon name="dashboard" :size="15" />返回总览
      </button>
    </template>
  </PageHeader>
  <div class="card">
    <EmptyState icon="alert" title="404" sub="请检查地址，或从左侧导航重新进入。" />
  </div>
</template>
