<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { api } from '../api/commands'
import type { BackendName, GlobalSettings, LogLine, ResetReport, SettingsPatch, StorageInfo } from '../api/types'
import { bytes, errorText, useVoice } from '../composables/useVoice'
import { useTheme } from '../composables/useTheme'
import NumberField from '../components/NumberField.vue'
import AppIcon from '../components/AppIcon.vue'
const voice = useVoice()
const { settings, status, metadata, locked, connected, busy } = voice
const { theme } = useTheme()
const backendNames: Record<BackendName, string> = { cpu: 'CPU', directml: 'DirectML', metal: 'Metal', tensorrt: 'TensorRT', rocm: 'ROCm' }
const draft = ref<GlobalSettings | null>(null)
const affinity = ref('')
const gpu = ref('')
const formError = ref('')
watch(() => JSON.stringify(settings.value?.global), () => {
  const value = settings.value?.global
  draft.value = value ? { ...value, cpu_affinity: [...value.cpu_affinity] } : null
  affinity.value = value?.cpu_affinity.join(', ') ?? ''
  gpu.value = value?.gpu_device?.toString() ?? ''
  formError.value = ''
}, { immediate: true })
const dirty = computed(() => !!draft.value && (JSON.stringify(draft.value) !== JSON.stringify(settings.value?.global) || affinity.value !== (settings.value?.global.cpu_affinity.join(', ') ?? '') || gpu.value !== (settings.value?.global.gpu_device?.toString() ?? '')))
async function applySettings() {
  if (!draft.value || !settings.value) return
  const parts = affinity.value.trim() ? affinity.value.split(/[,，\s]+/).filter(Boolean) : []
  if (parts.some(part => !/^\d+$/.test(part) || !Number.isSafeInteger(Number(part)))) { formError.value = 'CPU 亲和性请输入以逗号分隔的非负整数。'; return }
  if (gpu.value.trim() && (!/^\d+$/.test(gpu.value.trim()) || !Number.isSafeInteger(Number(gpu.value)))) { formError.value = 'GPU 索引请输入非负整数，或留空使用自动选择。'; return }
  const next: GlobalSettings = { ...draft.value, cpu_affinity: [...new Set(parts.map(Number))], gpu_device: gpu.value.trim() ? Number(gpu.value) : null }
  const patch = Object.fromEntries(Object.entries(next).filter(([key, value]) => JSON.stringify(value) !== JSON.stringify(settings.value!.global[key as keyof GlobalSettings]))) as SettingsPatch
  formError.value = ''
  if (!Object.keys(patch).length) return
  const result = await voice.run('settings', () => api.patch(patch))
  if (result) voice.notify(Object.values(result.value.effects).includes('rebuild') ? '设置已保存，需要重建的参数已交由引擎处理' : '设置已应用')
}
const exclusive = ref({ input_exclusive: false, output_exclusive: false })
watch(() => JSON.stringify(status.value && [status.value.route.input_exclusive, status.value.route.output_exclusive]), () => {
  if (status.value) exclusive.value = { input_exclusive: status.value.route.input_exclusive, output_exclusive: status.value.route.output_exclusive }
}, { immediate: true })
const exclusiveDirty = computed(() => !!status.value && (exclusive.value.input_exclusive !== status.value.route.input_exclusive || exclusive.value.output_exclusive !== status.value.route.output_exclusive))
async function applyExclusive() { if (status.value) await voice.run('exclusive', () => api.route({ ...status.value!.route, ...exclusive.value }), '设备独占设置已应用') }

const storage = ref<StorageInfo | null>(null)
const storageLoading = ref(false)
const storageError = ref('')
const resetTargets = ref<string[]>([])
const resetReport = ref<ResetReport | null>(null)
let disposed = false
async function loadStorage() {
  if (storageLoading.value || !connected.value) return
  storageLoading.value = true
  const epoch = status.value?.data_epoch
  try {
    const value = await api.storage()
    if (!disposed && epoch === status.value?.data_epoch) { storage.value = value; storageError.value = ''; resetTargets.value = resetTargets.value.filter(id => value.entries.some(entry => entry.id === id)) }
  } catch (error) { if (!disposed && epoch === status.value?.data_epoch) storageError.value = errorText(error) }
  finally {
    storageLoading.value = false
    if (!disposed && epoch !== status.value?.data_epoch) void loadStorage()
  }
}
async function clearCache() {
  if (!await voice.confirm('清理引擎缓存？', '此操作会先停止变声，再删除可重新生成的缓存文件。下次加载模型可能需要更多时间。', '停止并清理缓存')) return
  const result = await voice.run('clear-cache', api.clearCache)
  if (result && !disposed) { resetReport.value = result.value; await loadStorage() }
}
async function resetStorage() {
  const targets = [...resetTargets.value]
  if (!targets.length || !storage.value) return
  const labels = storage.value.entries.filter(entry => targets.includes(entry.id)).map(entry => entry.label).join('、')
  if (!await voice.confirm('重置所选本地数据？', `此操作会先停止变声，再删除：${labels}。此操作无法撤销，请确认需要保留的文件已有备份。`, '停止并重置数据')) return
  const result = await voice.run('reset-data', () => api.reset(targets))
  if (result && !disposed) { resetReport.value = result.value; resetTargets.value = []; await loadStorage(); await voice.refreshDevices() }
}
const logs = ref<LogLine[]>([])
const logsLoading = ref(false)
const logsError = ref('')
const logAfter = ref(0)
const liveLogs = ref(false)
const logLevel = ref('all')
const visibleLogs = computed(() => logs.value.filter(line => logLevel.value === 'all' || line.level === logLevel.value))
let logTimer: ReturnType<typeof setInterval> | undefined
async function loadLogs() {
  if (logsLoading.value || !metadata.value) return
  logsLoading.value = true
  const epoch = status.value?.data_epoch
  try {
    const page = await api.logs(logAfter.value)
    if (disposed || epoch !== status.value?.data_epoch) return
    const unique = new Map(logs.value.map(line => [line.seq, line]))
    for (const line of page) { unique.set(line.seq, line); logAfter.value = Math.max(logAfter.value, line.seq) }
    logs.value = [...unique.values()].sort((a, b) => a.seq - b.seq).slice(-500)
    logsError.value = ''
  } catch (error) { if (!disposed && epoch === status.value?.data_epoch) logsError.value = errorText(error) }
  finally {
    logsLoading.value = false
    if (!disposed && epoch !== status.value?.data_epoch) void loadLogs()
  }
}
watch(() => status.value?.data_epoch, (epoch, previous) => {
  if (previous === undefined || epoch === previous) return
  logs.value = []
  logAfter.value = 0
  logsError.value = ''
  storage.value = null
  resetTargets.value = []
  void loadLogs()
  void loadStorage()
})
watch(liveLogs, enabled => {
  clearInterval(logTimer)
  if (enabled) { void loadLogs(); logTimer = setInterval(() => { void loadLogs() }, 3000) }
})
const licenseText = ref<string | null>(null)
const licensesLoading = ref(false)
const licensesError = ref('')
async function loadLicenses() {
  if (licensesLoading.value || !metadata.value) return
  licensesLoading.value = true
  try { const value = await api.licenses(); if (!disposed) { licenseText.value = value; licensesError.value = '' } }
  catch (error) { if (!disposed) licensesError.value = errorText(error) }
  finally { licensesLoading.value = false }
}
watch(connected, value => { if (value) { void loadStorage(); void loadLogs() } })
onMounted(() => { void loadStorage(); void loadLogs() })
onBeforeUnmount(() => { disposed = true; clearInterval(logTimer) })
</script>
<template>
  <div class="view-stack">
    <section class="panel"><div class="setting-row first"><div><h2>外观</h2><p>选择舒适的界面色彩。</p></div><label class="field compact"><span class="sr-only">界面主题</span><select v-model="theme"><option value="system">跟随系统</option><option value="light">浅色</option><option value="dark">深色</option></select></label></div></section>
    <section class="panel"><div class="panel-heading"><div><h2>计算后端</h2><p>可用性由本机运行环境检测结果决定。</p></div><span v-if="metadata" class="tag">{{ metadata.cpu_supported ? 'CPU 指令集受支持' : 'CPU 指令集不受支持' }}</span></div><div v-if="metadata?.backends.length" class="backend-list"><div v-for="backend in metadata.backends" :key="backend.name" class="backend-row"><strong>{{ backendNames[backend.name] }}</strong><span class="badge" :class="{ positive: backend.available }">{{ backend.available ? '可用' : backend.compiled ? '未就绪' : '未编译支持' }}</span><span class="muted">{{ backend.reason || (backend.available ? '运行环境已就绪' : '当前环境不可用') }}</span></div></div><p v-else class="empty-inline">连接服务后显示实际可用后端。</p></section>
    <form v-if="draft" class="view-stack" @submit.prevent="applySettings"><fieldset :disabled="locked" class="view-stack">
      <section class="panel"><div class="panel-heading"><div><h2>引擎配置</h2><p>参数在应用时提交；部分变更会重建引擎。</p></div></div><div class="form-grid three">
        <label class="field"><span>计算后端</span><select v-model="draft.backend"><option v-for="backend in metadata?.backends" :key="backend.name" :value="backend.name" :disabled="!backend.available">{{ backendNames[backend.name] }}{{ backend.available ? '' : ' · 不可用' }}</option></select></label>
        <label class="field"><span>计算精度</span><select v-model="draft.precision"><option value="default">后端默认</option><option value="fp32">FP32</option><option value="fp16">FP16</option></select></label>
        <label class="field"><span>音高提取模式</span><select v-model="draft.f0_mode"><option value="rolling">滚动计算</option><option value="full">完整上下文</option></select></label>
        <NumberField v-model="draft.threads" label="CPU 线程数" :min="1" :max="64" hint="范围为 1–64，实际并行能力取决于处理器。" />
        <label class="field"><span>CPU 亲和性</span><input v-model="affinity" inputmode="text" placeholder="自动分配" /><small class="muted">核心索引以逗号分隔；留空不限制。</small></label>
        <label class="field"><span>GPU 设备索引</span><input v-model="gpu" type="text" inputmode="numeric" placeholder="自动选择" /><small class="muted">从 0 开始；留空自动选择。</small></label>
        <label class="field"><span>轻量模式</span><select v-model="draft.lite_mode"><option value="original">原始模式</option><option value="lite1">Lite 1</option><option value="lite2">Lite 2</option></select><small class="muted">Lite 2 的特征替换仅适用于 CPU 和 ContentVec；其他组合按 Lite 1 运行。</small></label>
        <NumberField v-model="draft.gpu_cache_max_gb" label="GPU 缓存上限" unit="GB" :min="0" :max="1024" :step="0.25" />
        <NumberField v-model="draft.max_backlog_sec" label="最大音频积压" unit="秒" :min="0.05" :max="10" :step="0.01" />
        <NumberField v-model="draft.crossfade_sec" label="交叉淡化" unit="秒" :min="0.01" :max="0.5" :step="0.01" />
        <NumberField v-model="draft.sola_sec" label="SOLA 对齐窗口" unit="秒" :min="0" :max="0.1" :step="0.01" />
      </div></section>
      <section class="panel"><div class="panel-heading"><div><h2>音频处理</h2><p>按实际录音环境选择降噪与音量处理。</p></div></div><div class="checkbox-grid"><label class="check-label"><input v-model="draft.noise_control" type="checkbox" />启用噪声控制</label><label class="check-label"><input v-model="draft.noise_filter" type="checkbox" />启用噪声滤波</label><label class="check-label"><input v-model="draft.noise_gate" type="checkbox" />启用噪声门</label><label class="check-label"><input v-model="draft.level_match" type="checkbox" />启用电平匹配</label><label class="check-label"><input v-model="draft.prevent_sleep" type="checkbox" />运行时阻止系统休眠</label></div><div class="form-grid three spaced"><NumberField v-model="draft.highpass_hz" label="高通截止频率" unit="Hz" :min="20" :max="1000" :step="10" :disabled="!draft.noise_control || !draft.noise_filter" /><NumberField v-model="draft.lowpass_hz" label="低通截止频率" unit="Hz" :min="1000" :max="8000" :step="10" :disabled="!draft.noise_control || !draft.noise_filter" /><NumberField v-model="draft.noise_gate_db" label="噪声门阈值" unit="dBFS" :min="-100" :max="0" :step="1" :disabled="!draft.noise_control || !draft.noise_gate" /><NumberField v-model="draft.level_match_rate" label="模型音量保留比例" :min="0" :max="1" :step="0.01" :disabled="!draft.noise_control || !draft.level_match" hint="0 跟随输入音量，1 保留模型音量。" /></div></section>
      <div v-if="formError" class="notice error" role="alert">{{ formError }}</div><div class="apply-bar"><span class="muted">{{ dirty ? '有尚未应用的配置' : '配置与本地引擎同步' }}</span><button class="primary" type="submit" :disabled="!dirty">{{ busy === 'settings' ? '应用中…' : '应用引擎与音频配置' }}</button></div>
    </fieldset></form>
    <section class="panel"><div class="panel-heading"><div><h2>设备独占模式</h2><p>独占设备可能影响其他应用使用同一音频设备；实际支持由后端判断。</p></div></div><form @submit.prevent="applyExclusive"><fieldset :disabled="locked"><div class="checkbox-grid"><label class="check-label"><input v-model="exclusive.input_exclusive" type="checkbox" />独占输入设备</label><label class="check-label"><input v-model="exclusive.output_exclusive" type="checkbox" />独占输出设备</label></div><div class="form-footer"><span class="muted">应用时可能重新打开设备。</span><button type="submit" :disabled="!exclusiveDirty">应用独占设置</button></div></fieldset></form><p v-if="status?.sleep_inhibit_warning" class="notice">{{ status.sleep_inhibit_warning }}</p><p v-if="status?.process_priority_warning" class="notice">{{ status.process_priority_warning }}</p><p v-if="status" class="muted spaced">当前进程优先级：{{ status.process_priority }} · 阻止休眠：{{ status.sleep_inhibited ? '已生效' : '未生效' }}</p></section>
    <section class="panel"><div class="panel-heading"><div><h2>本地存储</h2><p class="break-text">{{ storage?.data_dir || metadata?.paths.data || '连接服务后显示数据目录。' }}</p></div><div class="actions"><button :disabled="!connected || storageLoading || !!busy" @click="loadStorage"><AppIcon name="refresh" />刷新用量</button><button :disabled="locked" @click="voice.run('open-folder', api.openDataFolder)">打开数据目录</button></div></div><div v-if="storageError" class="notice error" role="alert">{{ storageError }}</div><div v-if="storage" class="storage-list"><label v-for="entry in storage.entries" :key="entry.id" class="storage-row"><span class="check-label"><input v-model="resetTargets" type="checkbox" :value="entry.id" :disabled="locked" />{{ entry.label }}</span><span class="mono">{{ bytes(entry.bytes) }}</span></label></div><p v-else class="empty-inline">{{ storageLoading ? '正在读取存储用量…' : '尚无存储用量信息。' }}</p><div class="form-footer"><span class="muted">重置只作用于勾选的类别，执行前需要确认。</span><div class="actions"><button :disabled="locked" @click="clearCache">清理引擎缓存</button><button class="text-danger" :disabled="locked || !resetTargets.length" @click="resetStorage">重置所选数据</button></div></div><div v-if="resetReport" class="notice" role="status"><div><strong>操作报告</strong><p>已删除 {{ resetReport.removed_files }} 个文件，释放 {{ bytes(resetReport.removed_bytes) }}。</p><ul v-if="resetReport.failed.length"><li v-for="(failure, index) in resetReport.failed" :key="index" class="break-text">{{ failure }}</li></ul><p v-else>所请求的清理已完成。</p></div></div></section>
    <section class="panel"><div class="panel-heading"><div><h2>诊断日志</h2><p>按序号增量读取，界面最多保留最近 500 条。</p></div><button :disabled="!metadata || logsLoading" @click="loadLogs">{{ logsLoading ? '读取中…' : '读取下一页 / 刷新' }}</button></div><div class="log-controls"><label class="check-label"><input v-model="liveLogs" type="checkbox" :disabled="!connected" />每 3 秒更新</label><label class="field compact"><span class="sr-only">日志级别</span><select v-model="logLevel"><option value="all">全部级别</option><option value="error">错误</option><option value="warn">警告</option><option value="info">信息</option><option value="debug">调试</option></select></label><span class="muted">已读取至 #{{ logAfter }} · 保留 {{ logs.length }} 条</span></div><div v-if="logsError" class="notice error" role="alert">{{ logsError }}</div><div class="log-list" tabindex="0" aria-label="诊断日志"><div v-for="line in visibleLogs" :key="line.seq" class="log-line" :class="`level-${line.level}`"><span class="log-seq">#{{ line.seq }}</span><span class="log-level">{{ line.level.toUpperCase() }}</span><span class="plain-text">{{ line.text }}</span></div><p v-if="!visibleLogs.length" class="empty-inline">{{ logsLoading ? '正在读取日志…' : '暂无符合条件的日志。' }}</p></div></section>
    <section class="panel"><div class="panel-heading"><div><h2>许可与关于</h2><p>KikyoVoice{{ metadata ? ` ${metadata.app_version}` : '' }} · 本地桌面声音转换工具</p></div><button :disabled="!metadata || licensesLoading" @click="loadLicenses">{{ licensesLoading ? '读取中…' : licenseText !== null ? '刷新许可文本' : '查看许可文本' }}</button></div><p v-if="metadata" class="muted break-text">日志目录：{{ metadata.paths.logs }}</p><div v-if="licensesError" class="notice error" role="alert">{{ licensesError }}</div><pre v-if="licenseText !== null" class="license-text">{{ licenseText || '后端返回的许可文本为空。' }}</pre></section>
  </div>
</template>
