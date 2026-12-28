<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { createVoice } from './composables/useVoice'
import { createTheme } from './composables/useTheme'
import AppIcon from './components/AppIcon.vue'
import ConfirmDialog from './components/ConfirmDialog.vue'
import WorkbenchView from './views/WorkbenchView.vue'
import ModelsView from './views/ModelsView.vue'
import ResourcesView from './views/ResourcesView.vue'
import SettingsView from './views/SettingsView.vue'
const voice = createVoice()
createTheme()
const { metadata, status, loading, connectionError, connected, toasts, confirmation, busy } = voice
const tabs = [
  { id: 'workbench', label: '工作台', title: '让声音，自由表达', subtitle: '选择声音，连接设备，开始你的实时变声。', component: WorkbenchView },
  { id: 'models', label: '声音模型', title: '收藏属于你的声音', subtitle: '在本地管理模型、检索索引与声音参数。', component: ModelsView },
  { id: 'resources', label: '运行资源', title: '准备好每一份资源', subtitle: '查看资源状态，按需下载或从本地导入。', component: ResourcesView },
  { id: 'settings', label: '应用设置', title: '找到适合你的配置', subtitle: '管理计算后端、音频处理与本地数据。', component: SettingsView },
] as const
const active = ref<string>('workbench')
const page = computed(() => tabs.find(tab => tab.id === active.value) ?? tabs[0])
const states = { stopped: '已停止', loading: '正在准备', running: '正在运行', error: '引擎异常' }
onMounted(() => { void voice.initialize() })
</script>
<template>
  <div class="app-shell">
    <aside class="sidebar">
      <a class="brand" href="#" @click.prevent="active = 'workbench'"><img src="/logo.svg" alt="" width="38" height="38" /><span>KikyoVoice<small>本地实时变声</small></span></a>
      <div class="nav-caption">你的声音空间</div>
      <nav aria-label="主导航"><button v-for="tab in tabs" :key="tab.id" :class="['nav-item', { active: active === tab.id }]" :aria-current="active === tab.id ? 'page' : undefined" :aria-label="tab.label" @click="active = tab.id"><AppIcon :name="tab.id" /><span>{{ tab.label }}</span><span v-if="active === tab.id" class="nav-mark" /></button></nav>
      <div class="sidebar-bottom"><div class="local-note"><span class="status-dot" :class="{ live: connected }" /><span>{{ connected ? '音频引擎已连接' : loading ? '正在连接音频引擎' : '音频引擎未就绪' }}</span></div><small class="muted">{{ metadata ? `v${metadata.app_version} · ${metadata.platform}` : 'KikyoVoice' }}</small></div>
    </aside>
    <main class="main-content">
      <header class="page-header"><div><p class="eyebrow">KIKYOVOICE / {{ page.id.toUpperCase() }}</p><h1>{{ page.title }}</h1><p class="muted">{{ page.subtitle }}</p></div><span class="badge" :class="{ positive: connected && status?.state === 'running' }"><span class="status-dot" :class="{ live: connected && status?.state === 'running' }" />{{ connected && status ? states[status.state] : '未连接' }}</span></header>
      <section v-if="connectionError || metadata?.startup_error || (metadata && !status)" class="notice error" role="alert"><div><strong>{{ metadata?.startup_error ? '本地引擎初始化失败' : '连接需要处理' }}</strong><p>{{ connectionError || metadata?.startup_error?.message || '后端尚未提供运行状态，请刷新重试。' }}</p><p v-if="metadata?.startup_error?.detail" class="break-text">{{ metadata.startup_error.detail }}</p></div><button :disabled="loading || !!busy" @click="voice.initialize()">{{ loading ? '连接中…' : '重新连接' }}</button></section>
      <div v-if="loading && !metadata" class="empty-state" role="status"><span class="loading-ring" /><h2>正在准备你的声音空间</h2><p>连接音频引擎并读取配置…</p></div>
      <component :is="page.component" v-else />
      <footer class="page-footer"><span>声音处理在本地进行</span><span>{{ busy ? '正在执行操作，请稍候…' : 'KikyoVoice · 让每一种声音都有可能' }}</span></footer>
    </main>
    <div class="toast-stack" aria-live="polite"><div v-for="toast in toasts" :key="toast.id" class="toast" :class="{ 'toast-error': toast.error }"><span>{{ toast.message }}</span><button class="icon-button" aria-label="关闭提示" @click="voice.dismissToast(toast.id)"><AppIcon name="close" /></button></div></div>
    <ConfirmDialog v-if="confirmation" />
  </div>
</template>
