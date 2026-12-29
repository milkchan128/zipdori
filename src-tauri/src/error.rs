use serde::Serialize;
use sevenzip::{Error, ItemError, Report};

/// Error for the UI, which turns `code` into a sentence in the user's language.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Failure {
    pub code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
}

impl Failure {
    pub fn new(code: &'static str) -> Self {
        Self { code, detail: None, files: Vec::new() }
    }

    /// Items that could not be extracted, if any.
    pub fn from_report(report: &Report) -> Option<Self> {
        let kinds = &report.errors;
        let any = |k| kinds.iter().any(|(_, x)| *x == k);
        let code = if kinds.is_empty() {
            return None;
        } else if any(ItemError::WrongPassword) {
            "itemsWrongPassword"
        } else if any(ItemError::Damaged) {
            "itemsDamaged"
        } else if any(ItemError::Unsupported) {
            "itemsUnsupported"
        } else {
            "itemsUnsafe"
        };
        Some(Self {
            code,
            detail: Some(kinds.len().to_string()),
            files: kinds.iter().take(100).map(|(n, _)| n.clone()).collect(),
        })
    }
}

impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        const DISK_FULL: i32 = 112;
        const HANDLE_DISK_FULL: i32 = 39;
        const SHARING_VIOLATION: i32 = 32;
        let code = match &e {
            Error::Engine(_) => "engine",
            Error::Unsupported => "unsupported",
            Error::PasswordRequired => "passwordRequired",
            Error::WrongPassword => "wrongPassword",
            Error::PasswordNotAscii => "passwordNotAscii",
            Error::Damaged => "damaged",
            Error::Cancelled => "cancelled",
            Error::Io(io) => match (io.raw_os_error(), io.kind()) {
                (Some(DISK_FULL | HANDLE_DISK_FULL), _) => "diskFull",
                (Some(SHARING_VIOLATION), _) => "inUse",
                (_, std::io::ErrorKind::NotFound) => "notFound",
                (_, std::io::ErrorKind::PermissionDenied) => "denied",
                _ => "io",
            },
            Error::Failed(_) => "failed",
        };
        let detail = matches!(code, "engine" | "io" | "failed").then(|| e.to_string());
        Self { code, detail, files: Vec::new() }
    }
}

impl From<std::io::Error> for Failure {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e).into()
    }
}
