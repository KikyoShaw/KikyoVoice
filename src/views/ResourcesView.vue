<script setup lang="ts">
import { computed } from 'vue'
import { api } from '../api/commands'
import type { ResourceFile, ResourceState } from '../api/types'
import { bytes, useVoice } from '../composables/useVoice'
import AppIcon from '../components/AppIcon.vue'
const voice = useVoice()
const { resources, locked, busy } = voice
const states: Record<ResourceState, string> = { missing: '待准备', downloading: '下载中', verifying: '校验中', ready: '已就绪', error: '需要重试' }
const transferring = computed(() => resources.value.some(resource => resource.state === 'downloading' || resource.state === 'verifying'))
const needsDownload = computed(() => resources.value.some(resource => (resource.required || resource.id === 'hubert' || resource.id === 'rmvpe') && (resource.state === 'missing' || resource.state === 'error')))
function progress(resource: ResourceFile) {
  const total = resource.total_bytes || resource.bytes
  return total > 0 ? `${bytes(resource.downloaded_bytes)} / ${bytes(total)} · ${Math.min(100, Math.floor(resource.downloaded_bytes / total * 100))}%` : `${bytes(resource.downloaded_bytes)} 已下载`
}
async function importResource(resource: ResourceFile) {
  if (resource.state === 'ready' && !await voice.confirm('替换本地资源？', `将为「${resource.name}」选择新的本地文件，并由后端校验。`, '选择文件')) return
  const result = await voice.run(`resource:${resource.id}`, () => api.importResource(resource.id))
  if (result?.value) voice.notify('本地资源已导入并校验')
}
</script>
<template>
  <div class="view-stack">
    <section class="panel resource-intro"><div><span class="eyebrow">运行环境</span><h2>本地引擎所需的基础资源</h2><p class="muted">首次使用前准备必要资源。下载会准备基础权重和当前音色需要的扩展资源；已有离线文件可直接导入。导入前会停止变声，完成后请重新开始。来源与校验信息可逐项查看。</p></div><button class="primary" :disabled="locked || transferring || !needsDownload" @click="voice.run('download-resources', api.downloadResources, '资源下载任务已提交')"><AppIcon name="resources" />{{ busy === 'download-resources' || transferring ? '正在准备资源…' : '下载 / 重试所需资源' }}</button></section>
    <div v-if="!resources.length" class="panel empty-state"><div class="empty-icon"><AppIcon name="resources" /></div><h2>尚无资源信息</h2><p>{{ voice.connected.value ? '后端未返回资源清单，可重新连接刷新。' : '连接本地服务后显示资源清单。' }}</p></div>
    <article v-for="resource in resources" :key="resource.id" class="panel resource-card">
      <div class="panel-heading"><div class="resource-title"><div class="resource-symbol"><AppIcon name="resources" /></div><div><h2>{{ resource.name }}</h2><p>{{ resource.file }} · {{ bytes(resource.bytes) }}</p></div></div><div class="actions"><span class="tag">{{ resource.required ? '必要资源' : '可选资源' }}</span><span class="badge" :class="{ positive: resource.state === 'ready', negative: resource.state === 'error' }">{{ states[resource.state] }}</span></div></div>
      <p v-if="resource.state === 'downloading'" class="resource-progress" role="status">{{ progress(resource) }}</p><p v-else-if="resource.state === 'verifying'" class="resource-progress" role="status">正在校验文件完整性，请稍候…</p>
      <div v-if="resource.error" class="notice error" role="alert">{{ resource.error }}</div>
      <div class="resource-card-footer"><details><summary>来源、许可与完整性</summary><dl class="resource-details"><div><dt>下载来源</dt><dd>{{ resource.url }}</dd></div><div><dt>许可说明</dt><dd class="plain-text">{{ resource.license }}</dd></div><div><dt>SHA-256</dt><dd class="mono">{{ resource.sha256 }}</dd></div><div><dt>本地路径</dt><dd>{{ resource.path }}</dd></div></dl></details><button :disabled="locked || transferring" @click="importResource(resource)">{{ busy === `resource:${resource.id}` ? '导入中…' : '导入本地文件' }}</button></div>
    </article>
  </div>
</template>
