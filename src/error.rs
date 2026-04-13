#![cfg_attr(not(windows), allow(dead_code))]

use std::fmt;
use std::io;

pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug)]
pub enum AppError {
    InvalidArgument(String),
    MissingValue(&'static str),
    Io(io::Error),
    Poisoned(&'static str),
    ChildHandleUnavailable,
    ChildExitedUnexpectedly(Option<i32>),
    ServiceStatusUnavailable,
    #[cfg(windows)]
    Service(windows_service::Error),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(message) => write!(f, "invalid argument: {message}"),
            Self::MissingValue(flag) => write!(f, "missing value for flag {flag}"),
            Self::Io(error) => write!(f, "I/O error: {error}"),
            Self::Poisoned(resource) => write!(f, "shared state poisoned: {resource}"),
            Self::ChildHandleUnavailable => write!(f, "child process handle is unavailable"),
            Self::ChildExitedUnexpectedly(code) => match code {
                Some(code) => write!(f, "child process exited unexpectedly with code {code}"),
                None => write!(f, "child process exited unexpectedly without an exit code"),
            },
            Self::ServiceStatusUnavailable => write!(f, "service status handle is unavailable"),
            #[cfg(windows)]
            Self::Service(error) => write!(f, "windows service error: {error}"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<io::Error> for AppError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

#[cfg(windows)]
impl From<windows_service::Error> for AppError {
    fn from(value: windows_service::Error) -> Self {
        Self::Service(value)
    }
}
