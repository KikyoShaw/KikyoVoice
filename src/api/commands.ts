import { invoke, isTauri } from '@tauri-apps/api/core'
import type { AudioDevice, ImportReport, LogLine, Model, ResetReport, ResourceFile, Route, Settings, SettingsPatch, SettingsResult, Snapshot, StorageInfo } from './types'

function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) return Promise.reject({ code: 'desktop_required', message: '请在 KikyoVoice 桌面应用中使用音频功能。', detail: null })
  return invoke<T>(command, args)
}
export const api = {
  snapshot: () => call<Snapshot>('get_snapshot'),
  models: () => call<Model[]>('get_models'),
  devices: () => call<AudioDevice[]>('get_devices'),
  importModel: () => call<ImportReport | null>('import_model'),
  selectModel: (id: string) => call<Settings>('select_model', { id }),
  updateModel: (id: string, name: string, description: string) => call<Model>('update_model', { id, name, description }),
  deleteModel: (id: string) => call<void>('delete_model', { id }),
  moveModel: (id: string, before: string | null) => call<Model[]>('move_model', { id, before }),
  attachIndex: (id: string) => call<Model | null>('attach_index', { id }),
  removeIndex: (id: string) => call<Model>('remove_index', { id }),
  setIcon: (id: string) => call<Model | null>('set_model_icon', { id }),
  removeIcon: (id: string) => call<Model>('remove_model_icon', { id }),
  icon: (id: string) => call<string | null>('get_model_icon', { id }),
  start: () => call<void>('start_engine'),
  stop: () => call<void>('stop_engine'),
  patch: (patch: SettingsPatch) => call<SettingsResult>('patch_settings', { patch }),
  route: (route: Route) => call<Route>('set_route', { route }),
  downloadResources: () => call<void>('download_resources'),
  importResource: (id: string) => call<ResourceFile[] | null>('import_resource', { id }),
  logs: (after = 0) => call<LogLine[]>('get_logs', { after }),
  storage: () => call<StorageInfo>('get_storage'),
  clearCache: () => call<ResetReport>('clear_cache'),
  reset: (targets: string[]) => call<ResetReport>('reset_data', { targets }),
  openDataFolder: () => call<void>('open_data_folder'),
  licenses: () => call<string>('get_licenses'),
}
export const STATUS_EVENT = 'voice://status'
