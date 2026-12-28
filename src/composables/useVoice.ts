import { computed, inject, onBeforeUnmount, provide, ref, shallowRef, type InjectionKey } from 'vue'
import { isTauri } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { api, STATUS_EVENT } from '../api/commands'
import type { AudioDevice, Model, RuntimeUpdate, Settings, Snapshot, Status, ResourceFile } from '../api/types'

export function errorText(error: unknown): string {
  if (typeof error === 'string') return error
  if (error && typeof error === 'object' && 'message' in error) {
    const value = error as { message: unknown; detail?: unknown }
    return `${String(value.message)}${value.detail ? ` · ${String(value.detail)}` : ''}`
  }
  return '操作未完成，请重试。'
}
export function bytes(value: number): string {
  if (!Number.isFinite(value) || value < 0) return '—'
  if (value < 1024) return `${value} B`
  const unit = Math.min(Math.floor(Math.log(value) / Math.log(1024)), 3)
  return `${(value / 1024 ** unit).toFixed(1)} ${['B', 'KB', 'MB', 'GB'][unit]}`
}
export function numberText(value: number | undefined, digits = 1): string {
  return value !== undefined && Number.isFinite(value) ? value.toFixed(digits) : '—'
}

export function createVoice() {
  const metadata = shallowRef<Snapshot | null>(null)
  const status = shallowRef<Status | null>(null)
  const settings = shallowRef<Settings | null>(null)
  const resources = shallowRef<ResourceFile[]>([])
  const models = shallowRef<Model[]>([])
  const devices = shallowRef<AudioDevice[]>([])
  const icons = ref<Record<string, { rev: number; src: string }>>({})
  const seq = ref(-1)
  const loading = ref(false)
  const connectionError = ref('')
  const modelsError = ref('')
  const devicesError = ref('')
  const modelsLoading = ref(false)
  const devicesLoading = ref(false)
  const busy = ref<string | null>(null)
  const toasts = ref<{ id: number; message: string; error: boolean }[]>([])
  const confirmation = ref<{ title: string; text: string; action: string } | null>(null)
  const connected = computed(() => !!metadata.value && !!status.value && !!settings.value && !metadata.value.startup_error)
  const locked = computed(() => !connected.value || !!busy.value || loading.value || status.value?.state === 'loading')
  const currentModel = computed(() => models.value.find(model => model.id === settings.value?.model_id) ?? null)
  let disposed = false
  let unlisten: UnlistenFn | undefined
  let initialization: Promise<void> | null = null
  let modelTask: Promise<void> | null = null
  let loadedModelsKey = ''
  let attemptedModelsKey = ''
  let iconEpoch: number | undefined
  let requestedIconIds: string[] = []
  let iconGeneration = 0
  let nextToast = 0
  let confirmResolve: ((value: boolean) => void) | null = null
  const toastTimers = new Map<number, ReturnType<typeof setTimeout>>()
  const modelKey = () => status.value ? `${status.value.data_epoch}:${status.value.models_rev}` : ''

  function dismissToast(id: number) {
    clearTimeout(toastTimers.get(id))
    toastTimers.delete(id)
    toasts.value = toasts.value.filter(item => item.id !== id)
  }
  function notify(message: string, error = false) {
    if (disposed) return
    while (toasts.value.length >= 4) dismissToast(toasts.value[0]!.id)
    const id = ++nextToast
    toasts.value.push({ id, message, error })
    toastTimers.set(id, setTimeout(() => dismissToast(id), error ? 10000 : 5500))
  }
  function confirm(title: string, text: string, action = '确认'): Promise<boolean> {
    if (disposed || confirmation.value) return Promise.resolve(false)
    confirmation.value = { title, text, action }
    return new Promise(resolve => { confirmResolve = resolve })
  }
  function answerConfirmation(value: boolean) {
    confirmation.value = null
    confirmResolve?.(value)
    confirmResolve = null
  }
  async function loadIcons(list: Model[]) {
    const generation = ++iconGeneration
    const visible = list.filter(model => requestedIconIds.includes(model.id)).slice(0, 12)
    icons.value = Object.fromEntries(visible.filter(model => model.has_icon && icons.value[model.id]?.rev === model.icon_rev).map(model => [model.id, icons.value[model.id]!]))
    const pending = visible.filter(model => model.has_icon && !icons.value[model.id])
    let cursor = 0
    async function worker() {
      while (!disposed && generation === iconGeneration && cursor < pending.length) {
        const model = pending[cursor++]!
        try {
          const src = await api.icon(model.id)
          if (disposed || generation !== iconGeneration) return
          const retainedBytes = Object.values(icons.value).reduce((total, item) => total + item.src.length * 2, 0)
          if (src && /^data:image\/(png|jpeg|webp|gif|bmp|svg\+xml);/i.test(src) && retainedBytes + src.length * 2 <= 8 * 1024 * 1024) {
            icons.value[model.id] = { rev: model.icon_rev, src }
          }
        } catch { /* Icons are optional; model operations remain usable. */ }
      }
    }
    await Promise.all([worker(), worker()])
  }
  function requestIcons(ids: string[]) {
    const next = [...new Set(ids)].slice(0, 12)
    if (JSON.stringify(next) === JSON.stringify(requestedIconIds)) return
    requestedIconIds = next
    void loadIcons(models.value)
  }
  function assignModels(list: Model[]) {
    const epoch = status.value?.data_epoch
    if (iconEpoch !== epoch) { icons.value = {}; iconEpoch = epoch }
    models.value = list
    void loadIcons(list)
  }
  function refreshModels(force = false): Promise<void> {
    if (force) { loadedModelsKey = ''; attemptedModelsKey = '' }
    if (modelTask) return modelTask
    if (!status.value || modelKey() === loadedModelsKey || modelKey() === attemptedModelsKey) return Promise.resolve()
    modelsLoading.value = true
    modelTask = (async () => {
      try {
        while (!disposed && status.value && modelKey() !== loadedModelsKey) {
          const key = modelKey()
          attemptedModelsKey = key
          const list = await api.models()
          if (disposed) return
          if (modelKey() !== key) continue
          assignModels(list)
          loadedModelsKey = key
          modelsError.value = ''
        }
      } catch (error) {
        if (!disposed) modelsError.value = errorText(error)
      } finally {
        modelsLoading.value = false
        modelTask = null
        if (!disposed && status.value && modelKey() !== attemptedModelsKey && modelKey() !== loadedModelsKey) void refreshModels()
      }
    })()
    return modelTask
  }
  function applyUpdate(update: RuntimeUpdate) {
    if (disposed || update.seq < seq.value) return
    seq.value = update.seq
    status.value = update.status
    settings.value = update.settings
    resources.value = update.resources
    if (metadata.value) void refreshModels()
  }
  function applySnapshot(snapshot: Snapshot) {
    if (disposed) return
    // Bootstrap metadata is independent of the sequenced runtime state.
    metadata.value = snapshot
    if (snapshot.seq >= seq.value) {
      seq.value = snapshot.seq
      status.value = snapshot.status
      settings.value = snapshot.settings
      resources.value = snapshot.resources
      if (snapshot.status) {
        loadedModelsKey = `${snapshot.status.data_epoch}:${snapshot.status.models_rev}`
        assignModels(snapshot.models)
        modelsError.value = ''
      }
    }
    void refreshModels()
  }
  async function refreshSnapshot() {
    const snapshot = await api.snapshot()
    applySnapshot(snapshot)
    if (!disposed) connectionError.value = ''
  }
  async function refreshDevices() {
    if (disposed || devicesLoading.value) return
    devicesLoading.value = true
    try {
      const list = await api.devices()
      if (!disposed) { devices.value = list; devicesError.value = '' }
    } catch (error) { if (!disposed) devicesError.value = errorText(error) }
    finally { devicesLoading.value = false }
  }
  function initialize(): Promise<void> {
    if (initialization) return initialization
    if (disposed) return Promise.resolve()
    loading.value = true
    const task = (async () => {
      try {
        if (!isTauri()) throw new Error('请在 KikyoVoice 桌面应用中打开。浏览器中无法连接本地音频引擎。')
        if (!unlisten) {
          const off = await listen<RuntimeUpdate>(STATUS_EVENT, event => applyUpdate(event.payload))
          if (disposed) { off(); return }
          unlisten = off
        }
        await refreshSnapshot()
        if (!disposed && status.value) await refreshDevices()
      } catch (error) { if (!disposed) connectionError.value = errorText(error) }
      finally { loading.value = false }
    })()
    initialization = task
    void task.finally(() => { initialization = null })
    return task
  }
  async function run<T>(key: string, task: () => Promise<T>, message?: string): Promise<{ value: T } | null> {
    if (!connected.value || !!busy.value || loading.value || (status.value?.state === 'loading' && key !== 'stop')) return null
    busy.value = key
    try {
      const value = await task()
      if (disposed) return null
      try { await refreshSnapshot() }
      catch (error) { connectionError.value = `操作已完成，状态刷新失败：${errorText(error)}` }
      if (message) notify(message)
      return { value }
    } catch (error) {
      notify(errorText(error), true)
      return null
    } finally { busy.value = null }
  }
  onBeforeUnmount(() => {
    disposed = true
    unlisten?.()
    unlisten = undefined
    ++iconGeneration
    for (const timer of toastTimers.values()) clearTimeout(timer)
    toastTimers.clear()
    answerConfirmation(false)
  })
  const voice = { metadata, status, settings, resources, models, devices, icons, seq, loading, connectionError, modelsError, devicesError, modelsLoading, devicesLoading, busy, toasts, confirmation, connected, locked, currentModel, notify, dismissToast, confirm, answerConfirmation, requestIcons, initialize, refreshSnapshot, refreshModels, refreshDevices, run }
  provide(voiceKey, voice)
  return voice
}
export type Voice = ReturnType<typeof createVoice>
const voiceKey: InjectionKey<Voice> = Symbol('KikyoVoice')
export function useVoice(): Voice {
  const voice = inject(voiceKey)
  if (!voice) throw new Error('KikyoVoice 状态尚未初始化。')
  return voice
}
