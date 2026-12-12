use serde::ser::Serializer;
use std::fmt;

#[derive(Debug, Clone)]
pub struct AppError(pub String);

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for AppError {}

impl serde::Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl From<String> for AppError {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<&str> for AppError {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<std::io::Error> for AppError {
    fn from(value: std::io::Error) -> Self {
        Self(value.to_string())
    }
}

impl From<st_core::store::StoreError> for AppError {
    fn from(value: st_core::store::StoreError) -> Self {
        Self(value.to_string())
    }
}

impl From<st_export::ExportError> for AppError {
    fn from(value: st_export::ExportError) -> Self {
        Self(value.to_string())
    }
}

impl From<st_chat::ChatError> for AppError {
    fn from(value: st_chat::ChatError) -> Self {
        Self(value.to_string())
    }
}

pub fn err<E: fmt::Display>(e: E) -> AppError {
    AppError(e.to_string())
}
