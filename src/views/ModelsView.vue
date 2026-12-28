<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue'
import { api } from '../api/commands'
import type { Model } from '../api/types'
import { bytes, useVoice } from '../composables/useVoice'
import AppIcon from '../components/AppIcon.vue'
const voice = useVoice()
const { models, settings, icons, locked, busy, modelsError, modelsLoading } = voice
const search = ref('')
const editor = ref<{ id: string; name: string; description: string } | null>(null)
const editorPanel = ref<HTMLElement | null>(null)
const filtered = computed(() => {
  const query = search.value.trim().toLocaleLowerCase()
  return models.value.filter(model => `${model.name} ${model.description}`.toLocaleLowerCase().includes(query))
})
const page = ref(1)
const pageCount = computed(() => Math.max(1, Math.ceil(filtered.value.length / 12)))
const visibleModels = computed(() => filtered.value.slice((page.value - 1) * 12, page.value * 12))
watch(search, () => { page.value = 1 })
watch(pageCount, count => { page.value = Math.min(page.value, count) })
watch(visibleModels, list => voice.requestIcons(list.map(model => model.id)), { immediate: true })
async function importModel() {
  const result = await voice.run('import-model', api.importModel)
  if (result?.value) voice.notify(result.value.warnings.length ? `已导入 ${result.value.model.name}。${result.value.warnings.join('；')}` : `已导入 ${result.value.model.name}`, !!result.value.warnings.length)
}
async function edit(model: Model) {
  editor.value = { id: model.id, name: model.name, description: model.description }
  await nextTick()
  editorPanel.value?.scrollIntoView({ block: 'center' })
  editorPanel.value?.querySelector('input')?.focus({ preventScroll: true })
}
async function saveEdit() {
  if (!editor.value || !editor.value.name.trim()) return
  const { id, name, description } = editor.value
  const result = await voice.run(`edit:${id}`, () => api.updateModel(id, name.trim(), description.trim()), '模型信息已保存')
  if (result) editor.value = null
}
async function remove(model: Model) {
  if (await voice.confirm(`删除「${model.name}」？`, '模型文件、附属索引及图标将从本地模型库中删除，此操作无法撤销。', '删除模型')) {
    const result = await voice.run(`delete:${model.id}`, () => api.deleteModel(model.id), '模型已删除')
    if (result && editor.value?.id === model.id) editor.value = null
  }
}
async function removeIndex(model: Model) {
  if (await voice.confirm('移除检索索引？', `将移除「${model.name}」的检索索引，保留声音模型。`, '移除索引')) await voice.run(`index:${model.id}`, () => api.removeIndex(model.id), '检索索引已移除')
}
async function attachIndex(model: Model) {
  const result = await voice.run(`index:${model.id}`, () => api.attachIndex(model.id))
  if (result?.value) voice.notify('检索索引已挂载')
}
async function setIcon(model: Model) {
  const result = await voice.run(`icon:${model.id}`, () => api.setIcon(model.id))
  if (result?.value) voice.notify('模型图标已更新')
}
async function move(model: Model, direction: -1 | 1) {
  const index = models.value.findIndex(item => item.id === model.id)
  const before = direction === -1 ? models.value[index - 1]?.id : models.value[index + 2]?.id ?? null
  if (before === undefined) return
  await voice.run(`move:${model.id}`, () => api.moveModel(model.id, before), '模型顺序已保存')
}
</script>
<template>
  <div class="view-stack">
    <section class="toolbar"><label class="search-field"><AppIcon name="search" /><input v-model="search" type="search" aria-label="搜索声音模型" placeholder="搜索模型名称或描述" /></label><div class="actions"><button :disabled="!voice.connected.value || modelsLoading || !!busy" @click="voice.refreshModels(true)"><AppIcon name="refresh" />刷新</button><button class="primary" :disabled="locked" @click="importModel"><AppIcon name="plus" />{{ busy === 'import-model' ? '导入中…' : '导入 .pth 模型' }}</button></div></section>
    <div v-if="modelsError" class="notice error" role="alert"><div><strong>模型列表读取失败</strong><p>{{ modelsError }}</p></div><button :disabled="modelsLoading" @click="voice.refreshModels(true)">重试</button></div>
    <div v-if="modelsLoading && !models.length" class="empty-state" role="status"><span class="loading-ring" /><p>正在读取本地模型…</p></div>
    <section v-else-if="!models.length" class="panel empty-state"><div class="empty-icon"><AppIcon name="models" /></div><h2>你的声音库，从这里开始</h2><p>导入一个本地 .pth 声音模型，所有模型与设置保存在这台设备上。</p><button class="primary" :disabled="locked" @click="importModel">导入第一个模型</button></section>
    <div v-else-if="!filtered.length" class="panel empty-state"><h2>没有匹配的声音</h2><p>试试其他名称，或清除搜索条件。</p><button @click="search = ''">清除搜索</button></div>
    <template v-else><p class="list-caption">{{ search ? `${filtered.length} 个搜索结果` : `${models.length} 个本地声音模型` }}</p><div class="model-grid"><article v-for="model in visibleModels" :key="model.id" :class="['panel model-card', { selected: settings?.model_id === model.id }]">
      <div class="model-card-header"><div class="model-art"><img v-if="icons[model.id]" :src="icons[model.id]!.src" :alt="`${model.name}图标`" loading="lazy" /><AppIcon v-else name="audio" /></div><span v-if="settings?.model_id === model.id" class="badge positive">当前声音</span><span v-else class="tag">本地模型</span></div>
      <h2>{{ model.name }}</h2><p class="model-description">{{ model.description || '暂无描述' }}</p><div class="inline-meta"><span>{{ model.sample_rate / 1000 }} kHz</span><span>{{ bytes(model.file_bytes) }}</span><span>{{ model.n_speakers }} 位说话人</span></div>
      <dl class="compact-details"><div><dt>音高提取</dt><dd>{{ model.has_f0 ? '支持' : '不支持' }}</dd></div><div><dt>检索索引</dt><dd>{{ model.has_index ? `${bytes(model.index_bytes)} · ${model.index_vectors.toLocaleString()} 向量` : '未挂载' }}</dd></div><div v-if="model.embedder"><dt>特征提取器</dt><dd>{{ model.embedder }}</dd></div><div v-if="model.vocoder"><dt>声码器</dt><dd>{{ model.vocoder }}</dd></div></dl>
      <div class="model-card-actions"><button :class="{ primary: settings?.model_id !== model.id }" :disabled="locked || settings?.model_id === model.id" @click="voice.run(`select:${model.id}`, () => api.selectModel(model.id), '声音模型已切换')">{{ settings?.model_id === model.id ? '正在使用' : '使用此声音' }}</button><button :disabled="locked" @click="edit(model)">编辑信息</button></div>
      <div class="model-tools"><button :disabled="locked" @click="attachIndex(model)">{{ model.has_index ? '替换索引' : '挂载索引' }}</button><button v-if="model.has_index" :disabled="locked" @click="removeIndex(model)">移除索引</button><button :disabled="locked" @click="setIcon(model)">{{ model.has_icon ? '替换图标' : '添加图标' }}</button><button v-if="model.has_icon" :disabled="locked" @click="voice.run(`icon:${model.id}`, () => api.removeIcon(model.id), '模型图标已移除')">移除图标</button></div>
      <div class="model-card-bottom"><div class="actions"><button class="small quiet" :disabled="locked || models[0]?.id === model.id" :aria-label="`上移${model.name}`" @click="move(model, -1)">上移</button><button class="small quiet" :disabled="locked || models[models.length - 1]?.id === model.id" :aria-label="`下移${model.name}`" @click="move(model, 1)">下移</button></div><button class="small text-danger" :disabled="locked" @click="remove(model)">删除模型</button></div>
    </article></div><div v-if="pageCount > 1" class="pagination"><span class="muted">第 {{ page }} / {{ pageCount }} 页 · 每页最多 12 个模型</span><div class="actions"><button :disabled="page <= 1" @click="page--">上一页</button><button :disabled="page >= pageCount" @click="page++">下一页</button></div></div></template>
    <section v-if="editor" ref="editorPanel" class="panel editor-panel"><div class="panel-heading"><div><h2>编辑模型信息</h2><p>修改显示名称与备注。</p></div><button class="icon-button" :disabled="!!busy" aria-label="关闭编辑" @click="editor = null"><AppIcon name="close" /></button></div><form @submit.prevent="saveEdit"><fieldset :disabled="locked"><div class="form-grid"><label class="field"><span>名称</span><input v-model="editor.name" required maxlength="120" /></label><label class="field"><span>描述</span><textarea v-model="editor.description" rows="3" maxlength="2000" /></label></div><div class="actions end"><button type="button" @click="editor = null">取消</button><button class="primary" type="submit" :disabled="!editor.name.trim()">保存信息</button></div></fieldset></form></section>
  </div>
</template>
