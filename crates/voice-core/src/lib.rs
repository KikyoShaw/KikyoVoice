//! 本地语音处理业务核心：模型管理、参数持久化、音频路由和转换线程。
//!
//! [`ServerCore`] 统一持有状态，控制层通过其方法发起操作。
//! 音频设备与 PCM 流端口相互独立；实际转换经 [`rvcn`] 调用原生流式推理 API。
//! 原生实现位于 `native/rvc`，Rust 绑定位于 `crates/rvcn`。
#[macro_use]
pub mod logging;
#[cfg(target_os = "linux")]
pub mod audio_map;
pub mod cache;
pub mod device;
pub mod error;
pub mod fetch;
pub mod gpu_runtime;
pub mod models;
pub mod os;
pub mod port;
pub mod resample;
pub mod reset;
mod ring;
pub mod samples;
pub mod service;
pub mod settings;
pub mod shared;
pub mod wasapi_exclusive;

pub use crate::service::{
    BuildStatus, EngineIndexStatus, EngineStatus, InputKind, Lite2Status, ModelPatch, OutputKind,
    PerfStatus, Route, ServerCore, ServerCoreOptions, State, Status,
};
pub use error::{ServerCoreError, ServerCoreResult};
pub use gpu_runtime::{GpuRuntimeState, GpuRuntimeStatus};
pub use models::{INDEX_DIM, ModelMeta, ModelStore, check_index};
pub use os::{ProcessPriority, ThreadPriority};
pub use port::{OutBlock, PortStatus, StreamPort};
pub use reset::{ResetReport, StorageInfo, Target as ResetTarget};
/// 変換エンジンのラッパー (特徴抽出モデルの種類 [`rvcn::Embedder`] など、アプリの層でも使う型のため)。
pub use rvcn;
pub use samples::{SampleProgress, SampleSpec, SampleState};
pub use settings::{Effect, GlobalSettings, ModelSettings, SettingsView};
pub use shared::{SharedOptions, SharedSpec, SharedState, SharedStatus};

/// このビルドの voice-core が持つ機能 (`GET /info` の capabilities)。
/// index / protect: 検索と保護の処理がエンジンに入っているか (どのバックエンドでも使える。GPU では検索だけ CPU で行う)。
pub const CAPABILITY_INDEX: bool = true;
pub const CAPABILITY_PROTECT: bool = true;
/// exclusive_mode: 音声デバイスを排他モードで開けるか (Windows の WASAPI だけ)。false の OS では、経路の
/// `input_exclusive` / `output_exclusive` は受け付けるが無視する。
pub const CAPABILITY_EXCLUSIVE_MODE: bool = device::EXCLUSIVE_MODE_AVAILABLE;

/// バックエンドの一覧 (使えない場合は理由つき)。
pub fn backends() -> Vec<rvcn::BackendStatus> {
    rvcn::backends()
}
