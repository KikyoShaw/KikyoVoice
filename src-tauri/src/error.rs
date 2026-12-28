use serde::Serialize;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Clone, Debug, Serialize)]
pub struct AppError {
    pub code: String,
    pub message: String,
    pub detail: Option<String>,
}

impl AppError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into(), detail: None }
    }
    pub fn io(error: impl std::fmt::Display) -> Self {
        Self { code: "io".into(), message: "文件操作未完成，请检查文件及目录权限。".into(), detail: Some(error.to_string()) }
    }
    pub fn internal(error: impl std::fmt::Display) -> Self {
        Self { code: "internal".into(), message: "操作未完成，请查看日志后重试。".into(), detail: Some(error.to_string()) }
    }
}

impl From<voice_core::ServerCoreError> for AppError {
    fn from(error: voice_core::ServerCoreError) -> Self {
        let message = match error.code {
            "invalid_argument" => "设置或文件格式不符合要求。",
            "not_found" => "所选模型或文件不存在，请刷新后重试。",
            "conflict" => "当前状态无法完成此操作，请等待正在进行的操作结束。",
            "unsupported" => "当前模型、设备或推理后端不支持此操作。",
            "too_large" => "文件超过允许的大小。",
            "forbidden" => "此操作不可用。",
            "engine" => "推理引擎未能完成操作。",
            "io" => "文件或设备操作未完成。",
            _ => "操作未完成。",
        };
        Self { code: error.code.into(), message: message.into(), detail: Some(error.message) }
    }
}
