use crate::{error::{AppError, AppResult}, runtime::{AppRuntime, ResourceFile, Snapshot}};
use base64::Engine;
use serde::Serialize;
use std::{collections::{BTreeMap, BTreeSet}, io::Read, path::{Path, PathBuf}, sync::Arc, time::Duration};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use voice_core::{ModelMeta, ModelPatch, Route, ServerCore, SettingsView};

type Runtime<'a> = State<'a, Arc<AppRuntime>>;

async fn job<T: Send + 'static>(work: impl FnOnce() -> AppResult<T> + Send + 'static) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(AppError::internal)?
}

fn pick_file(app: &AppHandle, title: &str, extensions: &[&str]) -> AppResult<Option<PathBuf>> {
    app.dialog().file().set_title(title).add_filter("支持的文件", extensions).blocking_pick_file()
        .map(|file| file.into_path().map_err(|_| AppError::new("invalid_argument", "请选择本地文件。"))).transpose()
}

fn check_file(path: &Path, limit: u64) -> AppResult<()> {
    let meta = std::fs::metadata(path).map_err(AppError::io)?;
    if !meta.is_file() { return Err(AppError::new("invalid_argument", "所选路径不是普通文件。")); }
    if meta.len() == 0 || meta.len() > limit { return Err(AppError::new("too_large", "文件为空或超过允许的大小。")); }
    Ok(())
}

#[tauri::command]
pub async fn get_snapshot(runtime: Runtime<'_>) -> AppResult<Snapshot> {
    let runtime = runtime.inner().clone();
    job(move || runtime.snapshot()).await
}

#[tauri::command]
pub async fn get_models(runtime: Runtime<'_>) -> AppResult<Vec<ModelMeta>> {
    let runtime = runtime.inner().clone();
    job(move || runtime.models()).await
}

#[tauri::command]
pub async fn get_devices(runtime: Runtime<'_>) -> AppResult<Vec<voice_core::device::DeviceEntry>> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| Ok(core.devices()?))).await
}

#[derive(Serialize)]
pub struct ImportReport { model: ModelMeta, warnings: Vec<String> }

#[tauri::command]
pub async fn import_model(app: AppHandle, runtime: Runtime<'_>) -> AppResult<Option<ImportReport>> {
    let runtime = runtime.inner().clone();
    job(move || {
        let Some(path) = pick_file(&app, "导入 RVC v2 语音模型", &["pth"])? else { return Ok(None) };
        check_file(&path, 1024 * 1024 * 1024)?;
        runtime.with_core(|core| {
            let name = path.file_stem().and_then(|v| v.to_str()).filter(|v| !v.is_empty()).unwrap_or("新音色");
            let model = core.models().import_file(&path, name)?;
            let mut warnings = Vec::new();
            if core.settings().model_id.is_none() {
                if let Err(error) = core.select_model(&model.id) { warnings.push(format!("模型已导入，选用未完成：{}", error.message)); }
            }
            Ok(Some(ImportReport { model, warnings }))
        })
    }).await
}

#[tauri::command]
pub async fn select_model(runtime: Runtime<'_>, id: String) -> AppResult<SettingsView> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| { core.select_model(&id)?; Ok(core.settings()) })).await
}

#[tauri::command]
pub async fn update_model(runtime: Runtime<'_>, id: String, name: String, description: String) -> AppResult<ModelMeta> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| Ok(core.patch_model(&id, &ModelPatch {
        name: Some(name), description: Some(description), ..Default::default()
    })?))).await
}

#[tauri::command]
pub async fn delete_model(runtime: Runtime<'_>, id: String) -> AppResult<()> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| Ok(core.delete_model(&id)?))).await
}

#[tauri::command]
pub async fn move_model(runtime: Runtime<'_>, id: String, before: Option<String>) -> AppResult<Vec<ModelMeta>> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| Ok(core.move_model(&id, before.as_deref())?))).await
}

#[tauri::command]
pub async fn attach_index(app: AppHandle, runtime: Runtime<'_>, id: String) -> AppResult<Option<ModelMeta>> {
    let runtime = runtime.inner().clone();
    job(move || {
        let Some(path) = pick_file(&app, "添加 768 维 IVF Flat 索引", &["index"])? else { return Ok(None) };
        check_file(&path, 2 * 1024 * 1024 * 1024)?;
        runtime.with_core(|core| Ok(Some(core.set_index_file(&id, &path)?)))
    }).await
}

#[tauri::command]
pub async fn remove_index(runtime: Runtime<'_>, id: String) -> AppResult<ModelMeta> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| Ok(core.remove_index(&id)?))).await
}

#[tauri::command]
pub async fn set_model_icon(app: AppHandle, runtime: Runtime<'_>, id: String) -> AppResult<Option<ModelMeta>> {
    let runtime = runtime.inner().clone();
    job(move || {
        let Some(path) = pick_file(&app, "选择音色头像", &["png", "jpg", "jpeg", "webp"])? else { return Ok(None) };
        const LIMIT: u64 = 4 * 1024 * 1024;
        check_file(&path, LIMIT)?;
        let mut bytes = Vec::new();
        std::fs::File::open(&path).map_err(AppError::io)?.take(LIMIT + 1).read_to_end(&mut bytes).map_err(AppError::io)?;
        if bytes.len() as u64 > LIMIT { return Err(AppError::new("too_large", "头像文件不可超过 4MB。")); }
        runtime.with_core(|core| Ok(Some(core.models().set_icon(&id, &bytes)?)))
    }).await
}

#[tauri::command]
pub async fn remove_model_icon(runtime: Runtime<'_>, id: String) -> AppResult<ModelMeta> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| Ok(core.models().remove_icon(&id)?))).await
}

#[tauri::command]
pub async fn get_model_icon(runtime: Runtime<'_>, id: String) -> AppResult<Option<String>> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| {
        if !core.models().get(&id)?.has_icon { return Ok(None); }
        let (mime, bytes, _) = core.models().icon(&id)?;
        Ok(Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))))
    })).await
}

#[tauri::command]
pub async fn start_engine(runtime: Runtime<'_>) -> AppResult<()> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| {
        runtime.require_backend(&core.settings().global.backend)?;
        Ok(core.start()?)
    })).await
}

#[tauri::command]
pub async fn stop_engine(runtime: Runtime<'_>) -> AppResult<()> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| Ok(core.stop()?))).await
}

#[derive(Serialize)]
pub struct SettingsResult { settings: SettingsView, effects: BTreeMap<String, voice_core::Effect> }

#[tauri::command]
pub async fn patch_settings(runtime: Runtime<'_>, patch: serde_json::Value) -> AppResult<SettingsResult> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| {
        if let Some(backend) = patch.get("backend").and_then(|v| v.as_str()) { runtime.require_backend(backend)?; }
        let (settings, effects) = core.patch_settings(&patch)?;
        Ok(SettingsResult { settings, effects: effects.into_iter().collect() })
    })).await
}

#[tauri::command]
pub async fn set_route(runtime: Runtime<'_>, route: Route) -> AppResult<Route> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| {
        if route.input != voice_core::InputKind::Mic || route.output != voice_core::OutputKind::Speaker {
            return Err(AppError::new("unsupported", "请选择本地音频设备。"));
        }
        core.set_route(route)?;
        Ok(core.route())
    })).await
}

#[tauri::command]
pub async fn download_resources(runtime: Runtime<'_>) -> AppResult<()> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| { core.shared_models().request_download(); Ok(()) })).await
}

#[tauri::command]
pub async fn import_resource(app: AppHandle, runtime: Runtime<'_>, id: String) -> AppResult<Option<Vec<ResourceFile>>> {
    let runtime = runtime.inner().clone();
    job(move || {
        let Some(path) = pick_file(&app, "导入公用模型权重", &["pt", "pth", "bin"])? else { return Ok(None) };
        runtime.with_core(|core| {
            if !core.shared_models().sources().iter().any(|s| s.name == id) { return Err(AppError::new("invalid_argument", "未知的资源类型。")); }
            core.stop()?;
            if !core.wait_settled(Duration::from_secs(60)) { return Err(AppError::new("conflict", "引擎尚未停止，未替换资源文件，请稍后重试。")); }
            core.shared_models().import_local(&id, &path).map_err(|error| AppError {
                code: "resource_import".into(), message: "资源导入未完成，请检查文件大小及 SHA-256。".into(), detail: Some(error),
            })?;
            Ok(Some(runtime.resources(core, &core.settings(), &core.status())?))
        })
    }).await
}

#[tauri::command]
pub async fn get_logs(after: u64) -> AppResult<Vec<voice_core::logging::Line>> {
    job(move || Ok(voice_core::logging::recent(400, voice_core::logging::Level::Debug, after))).await
}

const LOCAL_TARGETS: &[(&str, &str)] = &[
    ("settings", "全局设置"), ("model_settings", "音色参数"), ("models", "语音模型"),
    ("cache", "推理缓存"), ("shared_models", "公用模型资源"), ("logs", "运行日志"),
];

#[derive(Serialize)]
pub struct StorageEntry { id: String, label: String, bytes: u64 }
#[derive(Serialize)]
pub struct StorageInfo { data_dir: String, entries: Vec<StorageEntry> }

#[tauri::command]
pub async fn get_storage(runtime: Runtime<'_>) -> AppResult<StorageInfo> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| {
        let usage = core.storage();
        Ok(StorageInfo { data_dir: usage.data_dir, entries: LOCAL_TARGETS.iter().map(|(id, label)| {
            StorageEntry { id: (*id).into(), label: (*label).into(), bytes: usage.targets.iter().find(|t| t.target.name() == *id).map_or(0, |t| t.bytes) }
        }).collect() })
    })).await
}

#[derive(Serialize)]
pub struct ResetReport { removed_bytes: u64, removed_files: u64, failed: Vec<String> }

fn reset(core: &ServerCore, targets: &[String]) -> AppResult<ResetReport> {
    let mut selected = BTreeSet::new();
    for name in targets {
        if !LOCAL_TARGETS.iter().any(|(id, _)| *id == name) { return Err(AppError::new("invalid_argument", "无法清理该数据类别。")); }
        selected.insert(voice_core::ResetTarget::from_name(name).ok_or_else(|| AppError::new("invalid_argument", "未知的数据类别。"))?);
    }
    if selected.is_empty() { return Err(AppError::new("invalid_argument", "请至少选择一个数据类别。")); }
    let report = core.reset(&selected)?;
    Ok(ResetReport {
        removed_bytes: report.freed_bytes, removed_files: report.done.iter().map(|t| t.files).sum(),
        failed: report.failed.into_iter().map(|note| format!("{}：{}", note.path, note.reason)).collect(),
    })
}

#[tauri::command]
pub async fn reset_data(runtime: Runtime<'_>, targets: Vec<String>) -> AppResult<ResetReport> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| reset(core, &targets))).await
}

#[tauri::command]
pub async fn clear_cache(runtime: Runtime<'_>) -> AppResult<ResetReport> {
    let runtime = runtime.inner().clone();
    job(move || runtime.with_core(|core| reset(core, &["cache".into()]))).await
}

#[tauri::command]
pub async fn open_data_folder(app: AppHandle, runtime: Runtime<'_>) -> AppResult<()> {
    let path = runtime.data_dir.clone();
    job(move || {
        std::fs::create_dir_all(&path).map_err(AppError::io)?;
        app.opener().open_path(path.display().to_string(), None::<&str>).map_err(AppError::internal)
    }).await
}

#[tauri::command]
pub fn get_licenses() -> String {
    format!("{}\n\n{}", include_str!("../../THIRD_PARTY_NOTICES.md"), include_str!("../../LICENSE"))
}
