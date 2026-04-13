#![cfg_attr(not(windows), allow(dead_code))]

use crate::config::Config;

pub const WSL_EXE_PATH: &str = r"C:\Windows\System32\wsl.exe";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WslLaunch {
    pub program: &'static str,
    pub args: Vec<String>,
    pub script: String,
}

pub fn build_service_launch(config: &Config) -> WslLaunch {
    let script = build_service_script(config);
    WslLaunch {
        program: WSL_EXE_PATH,
        args: build_wsl_args(config, &script),
        script,
    }
}

pub fn build_stop_launch(config: &Config) -> WslLaunch {
    let script = build_stop_script(config);
    WslLaunch {
        program: WSL_EXE_PATH,
        args: build_wsl_args(config, &script),
        script,
    }
}

fn build_wsl_args(config: &Config, script: &str) -> Vec<String> {
    let mut args = Vec::new();

    if let Some(distro) = config.wsl_distro.as_deref() {
        args.push("-d".to_string());
        args.push(distro.to_string());
    }

    if let Some(user) = config.wsl_user.as_deref() {
        args.push("-u".to_string());
        args.push(user.to_string());
    }

    args.push("--".to_string());
    args.push("bash".to_string());
    args.push("-l".to_string());
    args.push("-c".to_string());
    args.push(script.to_string());

    args
}

fn build_service_script(config: &Config) -> String {
    let mut script = String::from("set -eu; ");
    script.push_str(&build_log_dir_assignment(config));
    script.push_str(
        "; PID_FILE=\"$LOG_DIR/agent.pid\"; LOG_FILE=\"$LOG_DIR/agent-$(date +%F).log\"; \
         mkdir -p -- \"$LOG_DIR\"; trap 'rm -f -- \"$PID_FILE\"' EXIT; printf '%s\\n' \"$$\" > \"$PID_FILE\";",
    );

    if let Some(username) = config.server_username.as_deref() {
        script.push_str(" export OPENCODE_SERVER_USERNAME=");
        script.push_str(&shell_quote(username));
        script.push(';');
    }

    if let Some(password) = config.server_password.as_deref() {
        script.push_str(" export OPENCODE_SERVER_PASSWORD=");
        script.push_str(&shell_quote(password));
        script.push(';');
    }

    script.push_str(" exec opencode ");
    script.push_str(config.mode.as_subcommand());
    script.push_str(" --hostname ");
    script.push_str(&shell_quote(&config.host));
    script.push_str(" --port ");
    script.push_str(&shell_quote(&config.port.to_string()));
    script.push_str(" >> \"$LOG_FILE\" 2>&1");

    script
}

fn build_stop_script(config: &Config) -> String {
    let mut script = String::from("set -eu; ");
    script.push_str(&build_log_dir_assignment(config));
    script.push_str(
        "; PID_FILE=\"$LOG_DIR/agent.pid\"; \
         if [ ! -f \"$PID_FILE\" ]; then exit 0; fi; \
         pid=\"$(cat \"$PID_FILE\" 2>/dev/null || true)\"; \
         if [ -z \"$pid\" ]; then exit 0; fi; \
         kill -TERM \"$pid\" 2>/dev/null || true",
    );
    script
}

fn build_log_dir_assignment(config: &Config) -> String {
    match config.log_location.as_deref() {
        Some(path) => format!("LOG_DIR={}", shell_quote(path)),
        None => "LOG_DIR=\"${HOME}/.log/opencode\"".to_string(),
    }
}

pub fn shell_quote(value: &str) -> String {
    let escaped = value.replace('\'', "'\"'\"'");
    format!("'{escaped}'")
}

#[cfg(test)]
mod tests {
    use crate::config::{Config, Mode};

    use super::{build_service_launch, build_stop_launch, shell_quote};

    #[test]
    fn shell_quote_handles_single_quotes() {
        let quoted = shell_quote("a'b c");
        assert_eq!(quoted, "'a'\"'\"'b c'");
    }

    #[test]
    fn service_launch_uses_default_home_log_dir() {
        let config = Config::default();
        let launch = build_service_launch(&config);

        assert_eq!(launch.program, r"C:\Windows\System32\wsl.exe");
        assert!(launch.args.iter().any(|arg| arg == "--"));
        assert!(launch.script.contains("LOG_DIR=\"${HOME}/.log/opencode\""));
        assert!(
            launch
                .script
                .contains("exec opencode web --hostname '127.0.0.1' --port '4096'")
        );
    }

    #[test]
    fn stop_launch_uses_optional_wsl_selectors() {
        let config = Config {
            wsl_distro: Some("arch".to_string()),
            wsl_user: Some("wwwhynot3".to_string()),
            mode: Mode::Serve,
            ..Config::default()
        };
        let launch = build_stop_launch(&config);

        assert_eq!(launch.args[0], "-d");
        assert_eq!(launch.args[1], "arch");
        assert_eq!(launch.args[2], "-u");
        assert_eq!(launch.args[3], "wwwhynot3");
        assert!(launch.script.contains("kill -TERM"));
    }
}
