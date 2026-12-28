export type EngineState = 'stopped' | 'loading' | 'running' | 'error'
export type BackendName = 'cpu' | 'directml' | 'metal' | 'tensorrt' | 'rocm'
export interface AppError { code: string; message: string; detail: string | null }
export interface ModelSettings { pitch_shift: number; index_ratio: number; chunk_sec: number; context_sec: number; speaker_id: number; protect: number }
export interface GlobalSettings {
  backend: BackendName; precision: 'default' | 'fp32' | 'fp16'; f0_mode: 'rolling' | 'full'
  threads: number; cpu_affinity: number[]; gpu_device: number | null
  lite_mode: 'original' | 'lite1' | 'lite2'; crossfade_sec: number; sola_sec: number
  input_gain_db: number; output_gain_db: number; monitor_gain_db: number
  max_backlog_sec: number; passthrough: boolean; noise_control: boolean; noise_filter: boolean
  highpass_hz: number; lowpass_hz: number; noise_gate: boolean; noise_gate_db: number
  level_match: boolean; level_match_rate: number; prevent_sleep: boolean; gpu_cache_max_gb: number
}
export interface Settings { model_id: string | null; model: ModelSettings | null; global: GlobalSettings }
export type SettingsPatch = Partial<ModelSettings & GlobalSettings>
export interface Model {
  id: string; name: string; description: string; sample_rate: number; has_f0: boolean
  n_speakers: number; embedder: string | null; vocoder: string | null; file_bytes: number
  created_unix: number; has_index: boolean; index_bytes: number; index_vectors: number
  index_lists: number; index_memory_bytes: number; index_rev: number
  has_icon: boolean; icon_type: string | null; icon_rev: number; settings: ModelSettings
}
export interface Route {
  input: 'mic' | 'ws'; output: 'speaker' | 'ws'; input_device: string | null
  output_device: string | null; monitor_device: string | null
  input_exclusive: boolean; output_exclusive: boolean
}
export interface AudioDevice { id: string; name: string; input: string | null; output: string | null; default_input: boolean; default_output: boolean; mode?: string }
export interface DeviceError { kind: string; direction: 'input' | 'output' | 'monitor'; device: string; message: string; suggest: string | null; exclusive?: boolean }
export interface PerfStatus {
  blocks: number; proc_ms_p50: number; proc_ms_p99: number; proc_ms_max: number; proc_ms_last: number
  index_ms_last: number; resample_ms_last: number; deadline_misses: number; input_dropped_ms: number
  device_in_overruns: number; device_out_underruns: number; device_out_overruns: number
  monitor_underruns: number; monitor_overruns: number; monitor_ms_last: number
  input_queue_ms: number; output_queue_ms: number; device_in_delay_ms: number; device_out_delay_ms: number
}
export interface EngineStatus {
  model: string; backend: BackendName; description: string; sample_rate: number; in_sample_rate: number
  out_sample_rate: number; has_f0: boolean; n_speakers: number; build_ms: number; latency_sec: number
  resample_delay_sec: number; chunk_sec: number; causal_hubert: boolean
}
export interface Status {
  state: EngineState; revision: number; model: string | null; engine: EngineStatus | null; route: Route
  input_device: string | null; output_device: string | null; monitor_device: string | null
  monitor_warning: string | null; perf: PerfStatus; input_level_db: number; output_level_db: number
  last_error: string | null; device_error: DeviceError | null; monitor_error: DeviceError | null
  process_priority: string; process_priority_warning: string | null; sleep_inhibited: boolean
  sleep_inhibit_warning: string | null; models_rev: number; data_epoch: number
  build: { started_unix_ms: number; expected_ms: number; stage: 'loading' | 'opening_devices'; reason: string | null; measured: boolean } | null
  noise: { gate_closed: boolean; gated_blocks: number; level_db: number; gain_db: number }
}
export type ResourceState = 'missing' | 'downloading' | 'verifying' | 'ready' | 'error'
export interface ResourceFile {
  id: string; name: string; file: string; url: string; bytes: number; sha256: string; license: string
  path: string; state: ResourceState; downloaded_bytes: number; total_bytes: number; error: string | null; required: boolean
}
export interface BackendInfo { name: BackendName; compiled: boolean; available: boolean; reason: string | null }
export interface RuntimeUpdate { seq: number; status: Status; settings: Settings; resources: ResourceFile[] }
export interface Snapshot {
  seq: number; app_version: string; platform: string; cpu_supported: boolean; startup_error: AppError | null
  paths: { data: string; logs: string }; backends: BackendInfo[]; models: Model[]
  status: Status | null; settings: Settings | null; resources: ResourceFile[]
}
export interface ImportReport { model: Model; warnings: string[] }
export interface SettingsResult { settings: Settings; effects: Record<string, 'immediate' | 'rebuild'> }
export interface LogLine { seq: number; level: 'error' | 'warn' | 'info' | 'debug'; text: string }
export interface StorageInfo { data_dir: string; entries: { id: string; label: string; bytes: number }[] }
export interface ResetReport { removed_bytes: number; removed_files: number; failed: string[] }
