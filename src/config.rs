#![cfg_attr(not(windows), allow(dead_code))]

use std::ffi::OsString;

use crate::error::{AppError, Result};

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Web,
    Serve,
}

impl Mode {
    pub fn as_subcommand(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Serve => "serve",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub wsl_distro: Option<String>,
    pub wsl_user: Option<String>,
    pub host: String,
    pub port: u16,
    pub server_username: Option<String>,
    pub server_password: Option<String>,
    pub mode: Mode,
    pub log_location: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            wsl_distro: None,
            wsl_user: None,
            host: DEFAULT_HOST.to_string(),
            port: DEFAULT_PORT,
            server_username: None,
            server_password: None,
            mode: Mode::Web,
            log_location: None,
        }
    }
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Self::from_args(std::env::args_os().skip(1))
    }

    pub fn from_args<I, S>(args: I) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        let mut config = Self::default();
        let mut args = args.into_iter().map(Into::into);

        while let Some(arg) = args.next() {
            let flag = os_string_to_string(arg);

            match flag.as_str() {
                "-d" => {
                    let value = next_value(&mut args, "-d")?;
                    config.wsl_distro = normalize_optional(value);
                }
                "-u" => {
                    let value = next_value(&mut args, "-u")?;
                    config.wsl_user = normalize_optional(value);
                }
                "-h" => {
                    let value = next_value(&mut args, "-h")?;
                    config.host =
                        normalize_optional(value).unwrap_or_else(|| DEFAULT_HOST.to_string());
                }
                "-p" => {
                    let value = next_value(&mut args, "-p")?;
                    config.port = if value.trim().is_empty() {
                        DEFAULT_PORT
                    } else {
                        value.parse::<u16>().map_err(|_| {
                            AppError::InvalidArgument(format!(
                                "port must be a valid u16 value, received {value}"
                            ))
                        })?
                    };
                }
                "-su" => {
                    let value = next_value(&mut args, "-su")?;
                    config.server_username = normalize_optional(value);
                }
                "-sp" => {
                    let value = next_value(&mut args, "-sp")?;
                    config.server_password = normalize_optional(value);
                }
                "-w" => {
                    config.mode = Mode::Web;
                }
                "-s" => {
                    config.mode = Mode::Serve;
                }
                "-ll" => {
                    let value = next_value(&mut args, "-ll")?;
                    config.log_location = normalize_optional(value);
                }
                other => {
                    return Err(AppError::InvalidArgument(format!(
                        "unsupported flag or positional argument: {other}"
                    )));
                }
            }
        }

        Ok(config)
    }
}

fn next_value<I>(args: &mut I, flag: &'static str) -> Result<String>
where
    I: Iterator<Item = OsString>,
{
    args.next()
        .map(os_string_to_string)
        .ok_or(AppError::MissingValue(flag))
}

fn normalize_optional(value: String) -> Option<String> {
    if value.trim().is_empty() {
        None
    } else {
        Some(value)
    }
}

fn os_string_to_string(value: OsString) -> String {
    value.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::{Config, Mode};

    #[test]
    fn uses_defaults_when_no_flags_are_present() {
        let config = Config::from_args(Vec::<String>::new()).expect("defaults should parse");

        assert_eq!(config.wsl_distro, None);
        assert_eq!(config.wsl_user, None);
        assert_eq!(config.host, "127.0.0.1");
        assert_eq!(config.port, 4096);
        assert_eq!(config.server_username, None);
        assert_eq!(config.server_password, None);
        assert_eq!(config.mode, Mode::Web);
        assert_eq!(config.log_location, None);
    }

    #[test]
    fn last_mode_flag_wins() {
        let config = Config::from_args(["-s", "-w", "-s"]).expect("mode flags should parse");
        assert_eq!(config.mode, Mode::Serve);
    }

    #[test]
    fn empty_optional_values_fall_back_to_defaults() {
        let config = Config::from_args(["-d", "", "-u", "", "-h", "", "-p", "", "-ll", ""])
            .expect("empty values should parse");

        assert_eq!(config.wsl_distro, None);
        assert_eq!(config.wsl_user, None);
        assert_eq!(config.host, "127.0.0.1");
        assert_eq!(config.port, 4096);
        assert_eq!(config.log_location, None);
    }
}
