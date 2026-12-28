<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { api } from '../api/commands'
import type { ModelSettings, Route } from '../api/types'
import { numberText, useVoice } from '../composables/useVoice'
import NumberField from '../components/NumberField.vue'
import AppIcon from '../components/AppIcon.vue'
const voice = useVoice()
const { status, settings, models, devices, currentModel, locked, busy, icons, devicesError, devicesLoading, resources } = voice
const route = ref<Route | null>(null)
const modelDraft = ref<ModelSettings | null>(null)
const gains = ref<{ input_gain_db: number; output_gain_db: number; monitor_gain_db: number } | null>(null)
const selected = ref('')
watch(currentModel, model => voice.requestIcons(model ? [model.id] : []), { immediate: true })
watch(() => JSON.stringify(status.value?.route), () => { route.value = status.value ? { ...status.value.route } : null }, { immediate: true })
watch(() => JSON.stringify(settings.value?.model), () => { modelDraft.value = settings.value?.model ? { ...settings.value.model } : null }, { immediate: true })
watch(() => settings.value?.model_id, id => { selected.value = id ?? '' }, { immediate: true })
watch(() => JSON.stringify(settings.value && [settings.value.global.input_gain_db, settings.value.global.output_gain_db, settings.value.global.monitor_gain_db]), () => {
  const global = settings.value?.global
  gains.value = global ? { input_gain_db: global.input_gain_db, output_gain_db: global.output_gain_db, monitor_gain_db: global.monitor_gain_db } : null
}, { immediate: true })
const inputs = computed(() => devices.value.filter(device => device.input !== null))
const outputs = computed(() => devices.value.filter(device => device.output !== null))
const running = computed(() => status.value?.state === 'running')
const missingResources = computed(() => resources.value.some(resource => resource.required && resource.state !== 'ready'))
const routeDirty = computed(() => JSON.stringify(route.value) !== JSON.stringify(status.value?.route ?? null))
const modelDirty = computed(() => JSON.stringify(modelDraft.value) !== JSON.stringify(settings.value?.model ?? null))
const gainsDirty = computed(() => {
  const value = gains.value
  const global = settings.value?.global
  return !!value && !!global && (value.input_gain_db !== global.input_gain_db || value.output_gain_db !== global.output_gain_db || value.monitor_gain_db !== global.monitor_gain_db)
})
async function selectModel() {
  const result = await voice.run('select-model', () => api.selectModel(selected.value), '已切换声音模型')
  if (!result) selected.value = settings.value?.model_id ?? ''
}
async function applyRoute() { if (route.value) await voice.run('route', () => api.route({ ...route.value! }), '音频路由已应用') }
async function applyModel() { if (modelDraft.value) await voice.run('model-settings', () => api.patch({ ...modelDraft.value! }), '声音参数已应用') }
async function applyGains() { if (gains.value) await voice.run('gains', () => api.patch({ ...gains.value! }), '音量已应用') }
async function togglePassthrough() { if (settings.value) await voice.run('passthrough', () => api.patch({ passthrough: !settings.value!.global.passthrough }), '直通状态已更新') }
</script>
<template>
  <div class="view-stack">
    <section class="hero-card">
      <div class="hero-main"><div class="model-art large"><img v-if="currentModel && icons[currentModel.id]" :src="icons[currentModel.id]!.src" alt="当前模型图标" /><AppIcon v-else name="audio" /></div><div class="hero-copy"><span class="eyebrow">当前声音</span><h2>{{ currentModel?.name || '选择你的第一个声音' }}</h2><p>{{ currentModel?.description || '导入本地 .pth 模型后，即可开启实时变声。' }}</p><div v-if="currentModel" class="inline-meta"><span>{{ currentModel.sample_rate / 1000 }} kHz</span><span>{{ currentModel.n_speakers }} 位说话人</span><span>{{ currentModel.has_index ? '已挂载检索索引' : '无检索索引' }}</span></div></div></div>
      <div class="hero-controls"><label class="field"><span>切换声音</span><select v-model="selected" :disabled="locked || !models.length" @change="selectModel"><option value="" disabled>请选择模型</option><option v-for="model in models" :key="model.id" :value="model.id">{{ model.name }}</option></select></label><button v-if="running || status?.state === 'loading'" class="danger" :disabled="!voice.connected.value || !!busy || voice.loading.value" @click="voice.run('stop', api.stop, '已请求停止变声')"><AppIcon name="stop" />{{ busy === 'stop' ? '正在停止…' : '停止变声' }}</button><button v-else class="primary" :disabled="locked || !currentModel || missingResources" @click="voice.run('start', api.start)"><AppIcon name="play" />{{ busy === 'start' || status?.state === 'loading' ? '正在启动…' : '开始变声' }}</button></div>
    </section>
    <p v-if="missingResources" class="notice">必要运行资源尚未就绪，请前往「运行资源」下载或导入。</p>
    <div v-if="status?.build" class="notice" role="status">{{ status.build.stage === 'opening_devices' ? '正在打开音频设备' : '正在加载声音引擎' }}{{ status.build.reason ? ` · ${status.build.reason}` : '' }}。首次准备可能需要一些时间。</div>
    <div v-if="status?.last_error" class="notice error" role="alert">{{ status.last_error }}</div>
    <div v-for="(error, index) in [status?.device_error, status?.monitor_error].filter(Boolean)" :key="index" class="notice error" role="alert"><div><strong>{{ error?.direction === 'input' ? '输入设备' : error?.direction === 'output' ? '输出设备' : '监听设备' }}异常</strong><p>{{ error?.message }}</p><p v-if="error?.suggest">{{ error.suggest }}</p></div></div>
    <div v-if="status?.monitor_warning" class="notice">{{ status.monitor_warning }}</div>
    <section class="panel">
      <div class="panel-heading"><div><h2>音频连接</h2><p>将输入声音送入引擎，并选择输出与监听设备。</p></div><button class="quiet" :disabled="!voice.connected.value || devicesLoading || !!busy" @click="voice.refreshDevices()"><AppIcon name="refresh" />{{ devicesLoading ? '刷新中…' : '刷新设备' }}</button></div>
      <div v-if="devicesError" class="notice error" role="alert">{{ devicesError }}</div>
      <p v-else-if="!devices.length && !devicesLoading" class="muted">尚未枚举到音频设备。可连接设备后刷新；系统默认设备由后端打开。</p>
      <form v-if="route" @submit.prevent="applyRoute"><fieldset :disabled="locked"><div class="form-grid three">
        <label class="field"><span>输入来源</span><select v-model="route.input"><option value="mic">麦克风 / 音频设备</option></select></label>
        <label class="field"><span>输出目标</span><select v-model="route.output"><option value="speaker">扬声器 / 虚拟声卡</option></select></label>
        <label class="field"><span>监听设备</span><select v-model="route.monitor_device"><option :value="null">关闭监听</option><option v-if="route.monitor_device && !outputs.some(d => d.id === route!.monitor_device)" :value="route.monitor_device">{{ route.monitor_device }}（当前配置）</option><option v-for="device in outputs" :key="device.id" :value="device.id">{{ device.name }}{{ device.default_output ? ' · 默认' : '' }}</option></select><small class="muted">建议佩戴耳机，避免声音回授。</small></label>
        <label class="field"><span>输入设备</span><select v-model="route.input_device" :disabled="route.input !== 'mic'"><option :value="null">系统默认输入</option><option v-if="route.input_device && !inputs.some(d => d.id === route!.input_device)" :value="route.input_device">{{ route.input_device }}（当前配置）</option><option v-for="device in inputs" :key="device.id" :value="device.id">{{ device.name }}{{ device.default_input ? ' · 默认' : '' }}</option></select></label>
        <label class="field"><span>输出设备</span><select v-model="route.output_device" :disabled="route.output !== 'speaker'"><option :value="null">系统默认输出</option><option v-if="route.output_device && !outputs.some(d => d.id === route!.output_device)" :value="route.output_device">{{ route.output_device }}（当前配置）</option><option v-for="device in outputs" :key="device.id" :value="device.id">{{ device.name }}{{ device.default_output ? ' · 默认' : '' }}</option></select></label>
      </div><div class="form-footer"><span class="muted">设备变更可能重新打开音频流。</span><button type="submit" :disabled="!routeDirty">{{ busy === 'route' ? '应用中…' : '应用音频连接' }}</button></div></fieldset></form>
    </section>
    <div class="two-columns">
      <section class="panel"><div class="panel-heading"><div><h2>声音塑形</h2><p>模型参数随当前声音保存。</p></div><span class="tag">模型参数</span></div><form v-if="modelDraft" @submit.prevent="applyModel"><fieldset :disabled="locked"><div class="form-grid">
        <NumberField v-model="modelDraft.pitch_shift" label="音调偏移" unit="半音" :min="-48" :max="48" :step="1" :disabled="!currentModel?.has_f0" :hint="currentModel?.has_f0 ? undefined : '当前模型不使用音高信息。'" />
        <NumberField v-model="modelDraft.speaker_id" label="说话人 ID" :min="0" :max="Math.max(0, (currentModel?.n_speakers ?? 1) - 1)" :disabled="(currentModel?.n_speakers ?? 1) <= 1" />
        <NumberField v-model="modelDraft.index_ratio" label="索引混合比例" :min="0" :max="1" :step="0.01" :disabled="!currentModel?.has_index" :hint="currentModel?.has_index ? '比例越高，越接近检索音色。' : '当前模型未挂载检索索引。'" />
        <NumberField v-model="modelDraft.protect" label="无声部保护" :min="0" :max="0.5" :step="0.01" :disabled="!currentModel?.has_f0 || !currentModel?.has_index" hint="0.5 表示关闭保护，需要音高信息与检索索引。" />
        <NumberField v-model="modelDraft.chunk_sec" label="音频分块" unit="秒" :min="0.01" :max="2" :step="0.01" />
        <NumberField v-model="modelDraft.context_sec" label="上下文长度" unit="秒" :min="0" :max="10" :step="0.01" />
      </div><div class="form-footer"><span class="muted">应用时可能重建引擎。</span><button type="submit" :disabled="!modelDirty">应用声音参数</button></div></fieldset></form><p v-else class="empty-inline">选择模型后可调整声音参数。</p></section>
      <section class="panel"><div class="panel-heading"><div><h2>音量与直通</h2><p>分别控制输入、输出和耳机监听。</p></div></div><form v-if="gains" @submit.prevent="applyGains"><fieldset :disabled="locked"><div class="form-grid">
        <NumberField v-model="gains.input_gain_db" label="输入增益" unit="dB" :min="-60" :max="24" :step="0.5" />
        <NumberField v-model="gains.output_gain_db" label="输出增益" unit="dB" :min="-60" :max="24" :step="0.5" />
        <NumberField v-model="gains.monitor_gain_db" label="监听增益" unit="dB" :min="-60" :max="24" :step="0.5" />
      </div><div class="form-footer"><span class="muted">调整后应用到音频链路。</span><button type="submit" :disabled="!gainsDirty">应用音量</button></div></fieldset></form><div class="setting-row"><div><strong>原声直通</strong><p>将输入原声送至输出。</p></div><button role="switch" :aria-checked="settings?.global.passthrough ?? false" :class="['switch', { on: settings?.global.passthrough }]" :disabled="locked" aria-label="原声直通" @click="togglePassthrough"><span /></button></div></section>
    </div>
    <section class="panel"><div class="panel-heading"><div><h2>运行信息</h2><p>{{ status?.engine?.description || '引擎启动后显示实际处理信息。' }}</p></div><span class="tag">实时文本</span></div><dl v-if="status" class="detail-grid">
      <div><dt>输入 / 输出电平</dt><dd>{{ numberText(status.input_level_db) }} / {{ numberText(status.output_level_db) }} dB</dd></div>
      <div><dt>每块处理耗时 · 最近 / P99</dt><dd>{{ numberText(status.perf.proc_ms_last) }} / {{ numberText(status.perf.proc_ms_p99) }} ms</dd></div>
      <div><dt>输入 / 输出队列</dt><dd>{{ numberText(status.perf.input_queue_ms) }} / {{ numberText(status.perf.output_queue_ms) }} ms</dd></div>
      <div><dt>算法延迟</dt><dd>{{ status.engine ? `${numberText(status.engine.latency_sec * 1000)} ms` : '—' }}</dd></div>
      <div><dt>处理块数 / 超期次数</dt><dd>{{ status.perf.blocks }} / {{ status.perf.deadline_misses }}</dd></div>
      <div><dt>设备输入溢出 / 输出欠载</dt><dd>{{ status.perf.device_in_overruns }} / {{ status.perf.device_out_underruns }}</dd></div>
      <div><dt>实际输入 / 输出设备</dt><dd>{{ status.input_device || '未打开' }} / {{ status.output_device || '未打开' }}</dd></div>
      <div><dt>噪声门</dt><dd>{{ settings?.global.noise_gate ? (status.noise.gate_closed ? '已关闭通道' : '允许通过') : '未启用' }}</dd></div>
    </dl><p v-else class="empty-inline">本地服务尚未提供运行信息。</p></section>
  </div>
</template>
