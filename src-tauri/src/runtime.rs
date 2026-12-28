use crate::error::{AppError, AppResult};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Arc, Condvar, Mutex, atomic::{AtomicBool, AtomicU64, Ordering}},
    thread::{self, JoinHandle},
    time::Duration,
};
use tauri::{AppHandle, Emitter};
use voice_core::{ModelMeta, ServerCore, ServerCoreOptions, SettingsView, SharedOptions, Status};

pub const STATUS_EVENT: &str = "voice://status";

#[derive(Clone, Serialize)]
pub struct BackendInfo {
    pub name: String,
    pub compiled: bool,
    pub available: bool,
    pub reason: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct ResourceFile {
    pub id: String,
    pub name: String,
    pub file: String,
    pub url: String,
    pub bytes: u64,
    pub sha256: String,
    pub license: String,
    pub path: String,
    pub state: voice_core::SharedState,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub error: Option<String>,
    pub required: bool,
}

#[derive(Clone, Serialize)]
pub struct RuntimeUpdate {
    pub seq: u64,
    pub status: Status,
    pub settings: SettingsView,
    pub resources: Vec<ResourceFile>,
}

#[derive(Serialize)]
pub struct Paths { pub data: String, pub logs: String }

#[derive(Serialize)]
pub struct Snapshot {
    pub seq: u64,
    pub app_version: &'static str,
    pub platform: &'static str,
    pub cpu_supported: bool,
    pub startup_error: Option<AppError>,
    pub paths: Paths,
    pub backends: Vec<BackendInfo>,
    pub models: Vec<ModelMeta>,
    pub status: Option<Status>,
    pub settings: Option<SettingsView>,
    pub resources: Vec<ResourceFile>,
}

#[derive(Default)]
struct ModelCache { revision: Option<(u64, u64)>, models: Vec<ModelMeta> }

pub struct AppRuntime {
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    core: Mutex<Option<Arc<ServerCore>>>,
    backends: Mutex<Vec<BackendInfo>>,
    startup_error: Mutex<Option<AppError>>,
    initialized: Mutex<bool>,
    initialized_cv: Condvar,
    initializer: Mutex<Option<JoinHandle<()>>>,
    bridge: Mutex<Option<JoinHandle<()>>>,
    model_cache: Mutex<ModelCache>,
    operations: Mutex<()>,
    publication: Mutex<()>,
    sequence: AtomicU64,
    pub closing: AtomicBool,
    pub shutdown_complete: AtomicBool,
}

impl AppRuntime {
    pub fn new(data_dir: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            log_dir: data_dir.join("logs"), data_dir,
            core: Mutex::new(None), backends: Mutex::new(Vec::new()),
            startup_error: Mutex::new(None), initialized: Mutex::new(false),
            initialized_cv: Condvar::new(), initializer: Mutex::new(None), bridge: Mutex::new(None),
            model_cache: Mutex::new(ModelCache::default()), operations: Mutex::new(()),
            publication: Mutex::new(()), sequence: AtomicU64::new(0),
            closing: AtomicBool::new(false), shutdown_complete: AtomicBool::new(false),
        })
    }

    pub fn launch(self: &Arc<Self>, app: AppHandle) -> std::io::Result<()> {
        let runtime = self.clone();
        let handle = thread::Builder::new().name("voice-init".into()).spawn(move || {
            let initialization = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| runtime.initialize_core()))
                .unwrap_or_else(|_| Err(AppError::new("internal", "引擎初始化异常，请查看日志并重新启动应用。")));
            match initialization {
                Ok(core) => {
                    if !runtime.closing.load(Ordering::Acquire) {
                        *runtime.core.lock().unwrap_or_else(|p| p.into_inner()) = Some(Arc::new(core));
                    }
                }
                Err(error) => {
                    voice_core::log_error!("app", "initialization failed: {:?}", error);
                    *runtime.startup_error.lock().unwrap_or_else(|p| p.into_inner()) = Some(error);
                }
            }
            if !runtime.closing.load(Ordering::Acquire) && runtime.core.lock().unwrap_or_else(|p| p.into_inner()).is_some() {
                if let Err(error) = runtime.start_bridge(app) {
                    voice_core::log_error!("app", "status worker failed: {error}");
                    *runtime.startup_error.lock().unwrap_or_else(|p| p.into_inner()) = Some(AppError::io(error));
                }
            }
            *runtime.initialized.lock().unwrap_or_else(|p| p.into_inner()) = true;
            runtime.initialized_cv.notify_all();
        })?;
        *self.initializer.lock().unwrap_or_else(|p| p.into_inner()) = Some(handle);
        Ok(())
    }

    fn initialize_core(&self) -> AppResult<ServerCore> {
        std::fs::create_dir_all(&self.data_dir).map_err(AppError::io)?;
        let log_error = voice_core::logging::init(voice_core::logging::LogOptions {
            dir: Some(self.log_dir.clone()), stderr: cfg!(debug_assertions),
            data_dir: Some(self.data_dir.clone()), ..Default::default()
        }).err();
        if let Some(error) = log_error { voice_core::log_error!("app", "file logger unavailable: {error}"); }
        if !cpu_supported() {
            return Err(AppError::new("unsupported", "当前处理器不支持所需的 AVX2、FMA 和 F16C 指令，无法运行变声引擎。"));
        }
        // All native entry points, including capability probing, follow the CPU check.
        let backends = voice_core::backends().into_iter().filter_map(|backend| {
            let name = backend.backend.name();
            if name != "cpu" && name != "directml" { return None; }
            let compiled = backend.available;
            let readiness = if !compiled {
                Err(backend.reason)
            } else if name == "directml" {
                voice_core::rvcn::directml_runtime_ready()
            } else { Ok(()) };
            Some(BackendInfo {
                name: name.into(), compiled, available: readiness.is_ok(), reason: readiness.err(),
            })
        }).collect::<Vec<_>>();
        *self.backends.lock().unwrap_or_else(|p| p.into_inner()) = backends;
        let shared_dir = self.data_dir.join("shared");
        let core = ServerCore::new(ServerCoreOptions {
            data_dir: self.data_dir.clone(), hubert: shared_dir.join("hubert_base.pt"),
            rmvpe: shared_dir.join("rmvpe.pt"), causal_hubert: None,
            cache_dir: Some(self.data_dir.join("cache")), device_rate: 48_000, device_period_ms: 10,
            thread_priority: voice_core::ThreadPriority::Audio,
            process_priority: voice_core::ProcessPriority::default(),
            shared: SharedOptions {
                auto_download: false, embedder_dir: Some(shared_dir.join("embedders")),
                causal_hubert_dir: Some(shared_dir.join("causal_hubert")), ..Default::default()
            }, all_audio_devices: false,
        })?;
        let mut route = core.route();
        route.input = voice_core::InputKind::Mic;
        route.output = voice_core::OutputKind::Speaker;
        core.set_route(route)?;
        let selected = core.settings().global.backend;
        if self.require_backend(&selected).is_err() {
            core.patch_settings(&serde_json::json!({"backend": "cpu"}))?;
            voice_core::log_info!("app", "saved backend unavailable; CPU selected");
        }
        voice_core::log_info!("app", "desktop runtime initialized version={}", env!("CARGO_PKG_VERSION"));
        Ok(core)
    }

    fn wait_initialized(&self) -> AppResult<()> {
        let ready = self.initialized.lock().map_err(AppError::internal)?;
        let (ready, timeout) = self.initialized_cv.wait_timeout_while(ready, Duration::from_secs(60), |done| {
            !*done && !self.closing.load(Ordering::Acquire)
        }).map_err(AppError::internal)?;
        if self.closing.load(Ordering::Acquire) { return Err(AppError::new("closing", "应用正在关闭。")); }
        if !*ready && timeout.timed_out() { return Err(AppError::new("initializing", "引擎仍在初始化，请稍后重试。")); }
        Ok(())
    }

    pub fn core(&self) -> AppResult<Arc<ServerCore>> {
        self.wait_initialized()?;
        self.core.lock().map_err(AppError::internal)?.clone().ok_or_else(|| {
            self.startup_error.lock().unwrap_or_else(|p| p.into_inner()).clone()
                .unwrap_or_else(|| AppError::new("unavailable", "音频引擎尚不可用。"))
        })
    }

    pub fn with_core<T>(&self, action: impl FnOnce(&ServerCore) -> AppResult<T>) -> AppResult<T> {
        let _operation = self.operations.lock().map_err(AppError::internal)?;
        let core = self.core()?;
        if self.closing.load(Ordering::Acquire) { return Err(AppError::new("closing", "应用正在关闭。")); }
        action(&core)
    }

    pub fn require_backend(&self, name: &str) -> AppResult<()> {
        let backends = self.backends.lock().map_err(AppError::internal)?;
        if let Some(backend) = backends.iter().find(|b| b.name == name) {
            if backend.available { return Ok(()); }
            return Err(AppError { code: "unsupported".into(), message: "所选推理后端当前不可用。".into(), detail: backend.reason.clone() });
        }
        Err(AppError::new("unsupported", "当前应用不提供此推理后端。"))
    }

    fn update_model_cache(&self, core: &ServerCore, revision: (u64, u64)) -> AppResult<()> {
        let mut cache = self.model_cache.lock().map_err(AppError::internal)?;
        if cache.revision != Some(revision) {
            cache.models = core.models_ordered()?;
            cache.revision = Some(revision);
        }
        Ok(())
    }

    pub fn models(&self) -> AppResult<Vec<ModelMeta>> {
        self.with_core(|core| {
            let status = core.status();
            self.update_model_cache(core, (status.models_rev, status.data_epoch))?;
            Ok(self.model_cache.lock().map_err(AppError::internal)?.models.clone())
        })
    }

    pub fn resources(&self, core: &ServerCore, settings: &SettingsView, status: &Status) -> AppResult<Vec<ResourceFile>> {
        self.update_model_cache(core, (status.models_rev, status.data_epoch))?;
        let cache = self.model_cache.lock().map_err(AppError::internal)?;
        let model = cache.models.iter().find(|m| Some(&m.id) == settings.model_id.as_ref());
        let embedder = model.map(|m| m.embedder_name()).unwrap_or("contentvec");
        let sm = &status.shared_models;
        let paths = core.shared_models().paths();
        Ok(core.shared_models().sources().into_iter().zip(paths).filter_map(|(spec, path)| {
            let state = match spec.name {
                "hubert" => Some(&sm.hubert),
                "rmvpe" => Some(&sm.rmvpe),
                name => sm.embedders.iter().find(|v| v.name == name).map(|v| &v.file)
                    .or_else(|| sm.causal_huberts.iter().find(|v| v.name == name).map(|v| &v.file)),
            }?;
            let required = match spec.name {
                "hubert" => embedder == "contentvec",
                "rmvpe" => model.is_none_or(|m| m.has_f0),
                "lite2" => settings.global.lite_mode == "lite2" && settings.global.backend == "cpu" && embedder == "contentvec",
                name => embedder == name,
            };
            let name = match spec.name { "hubert" => "ContentVec / HuBERT", "rmvpe" => "RMVPE 音高模型", "lite2" => "轻量模式 2 特征模型", name => name };
            Some(ResourceFile {
                id: spec.name.into(), name: name.into(), file: spec.file.into(), url: spec.url,
                bytes: spec.bytes, sha256: spec.sha256, license: spec.license.into(),
                path: path.display().to_string(), state: state.state, downloaded_bytes: state.bytes,
                total_bytes: state.total, error: state.error.clone(), required,
            })
        }).collect())
    }

    pub fn snapshot(&self) -> AppResult<Snapshot> {
        self.wait_initialized()?;
        let _publication = self.publication.lock().map_err(AppError::internal)?;
        let core = self.core.lock().map_err(AppError::internal)?.clone();
        let (status, settings, resources, models) = if let Some(core) = core {
            let status = core.status();
            let settings = core.settings();
            let resources = self.resources(&core, &settings, &status)?;
            let models = self.model_cache.lock().map_err(AppError::internal)?.models.clone();
            (Some(status), Some(settings), resources, models)
        } else { (None, None, Vec::new(), Vec::new()) };
        Ok(Snapshot {
            seq: self.sequence.fetch_add(1, Ordering::AcqRel) + 1,
            app_version: env!("CARGO_PKG_VERSION"), platform: std::env::consts::OS, cpu_supported: cpu_supported(),
            startup_error: self.startup_error.lock().map_err(AppError::internal)?.clone(),
            paths: Paths { data: self.data_dir.display().to_string(), logs: self.log_dir.display().to_string() },
            backends: self.backends.lock().map_err(AppError::internal)?.clone(), models, status, settings, resources,
        })
    }

    fn start_bridge(self: &Arc<Self>, app: AppHandle) -> std::io::Result<()> {
        let weak = Arc::downgrade(self);
        let handle = thread::Builder::new().name("voice-status".into()).spawn(move || {
            let mut last_key = None;
            loop {
                let Some(runtime) = weak.upgrade() else { break };
                if runtime.closing.load(Ordering::Acquire) { break; }
                if let Ok(core) = runtime.core() {
                    let key = core.status_key();
                    if last_key != Some(key.clone()) {
                        let _publication = runtime.publication.lock().unwrap_or_else(|p| p.into_inner());
                        let status = core.status();
                        let settings = core.settings();
                        match runtime.resources(&core, &settings, &status) {
                            Ok(resources) => {
                                let update = RuntimeUpdate { seq: runtime.sequence.fetch_add(1, Ordering::AcqRel) + 1, status, settings, resources };
                                if app.emit(STATUS_EVENT, &update).is_err() { break; }
                                last_key = Some(key);
                            }
                            Err(error) => { voice_core::log_error!("app", "status snapshot failed: {:?}", error); break; }
                        }
                    }
                }
                drop(runtime);
                thread::sleep(Duration::from_millis(150));
            }
        })?;
        *self.bridge.lock().unwrap_or_else(|p| p.into_inner()) = Some(handle);
        Ok(())
    }

    pub fn shutdown(&self) {
        self.closing.store(true, Ordering::Release);
        self.initialized_cv.notify_all();
        if let Some(handle) = self.initializer.lock().unwrap_or_else(|p| p.into_inner()).take() { let _ = handle.join(); }
        if let Some(handle) = self.bridge.lock().unwrap_or_else(|p| p.into_inner()).take() { let _ = handle.join(); }
        let _operation = self.operations.lock().unwrap_or_else(|p| p.into_inner());
        let _publication = self.publication.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(core) = self.core.lock().unwrap_or_else(|p| p.into_inner()).take() {
            let _ = core.stop();
            core.flush();
            drop(core);
        }
        voice_core::logging::flush(Duration::from_secs(2));
        self.shutdown_complete.store(true, Ordering::Release);
    }
}

pub fn cpu_supported() -> bool {
    #[cfg(target_arch = "x86_64")]
    { std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") && std::is_x86_feature_detected!("f16c") }
    #[cfg(not(target_arch = "x86_64"))]
    { false }
}
