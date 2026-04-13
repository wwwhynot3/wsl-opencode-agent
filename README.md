# WslOpenCodeAgent

`WslOpenCodeAgent` is a lightweight Windows service written in Rust. Its only job is to launch `opencode` inside WSL2, wait for that process to exit, and let Windows SCM handle restart policy.

## Features

- Native Windows service built on `windows-service`
- Zero third-party runtime dependencies beyond `windows-service`
- Hand-written flag parsing with last-value-wins behavior
- Silent `wsl.exe` launch with no inherited I/O handling
- Graceful stop path that tries `SIGTERM` inside WSL before falling back to `kill()`
- SCM-owned crash recovery with no internal retry loop

## Project Layout

```text
.
├── Cargo.toml
├── README.md
├── deploy-service.ps1
└── src
    ├── command.rs
    ├── config.rs
    ├── error.rs
    ├── main.rs
    ├── process.rs
    └── service.rs
```

## Runtime Model

1. SCM starts the service process.
2. The service parses process flags from `std::env::args()`.
3. The service launches `C:\Windows\System32\wsl.exe`.
4. WSL starts `bash -l -c "<script>"`.
5. The shell creates the log directory, writes a PID file, exports optional credentials, and `exec`s `opencode`.
6. The Rust service blocks on the Windows child process handle.
7. If the child exits without a user initiated stop, the service exits with code `1` so SCM can restart it.
8. On stop, the service sends `SIGTERM` to the Linux PID, waits up to 5 seconds, then falls back to `child.kill()` if needed.

## Architecture

### `src/config.rs`

Parses service flags, applies defaults, and normalizes empty values back to optional `None`.

### `src/command.rs`

Builds the `wsl.exe` argument list and shell scripts for both startup and graceful stop. All shell-bound dynamic values are single-quote escaped.

### `src/process.rs`

Owns child process spawning, blocking wait via the Windows process handle, graceful stop, timeout polling, and force kill fallback.

### `src/service.rs`

Implements the Windows service lifecycle, service status reporting, and stop-event wiring.

### `src/error.rs`

Contains the shared application error type and `Result` alias.

## Service Flags

The executable accepts the following flags:

| Flag | Meaning | Default |
| --- | --- | --- |
| `-d <wsl_distro>` | WSL distro passed to `wsl.exe -d` | omitted |
| `-u <wsl_user>` | WSL user passed to `wsl.exe -u` | omitted |
| `-h <hostname>` | `opencode` listen address | `127.0.0.1` |
| `-p <port>` | `opencode` port | `4096` |
| `-su <server_username>` | exported as `OPENCODE_SERVER_USERNAME` | omitted |
| `-sp <server_password>` | exported as `OPENCODE_SERVER_PASSWORD` | omitted |
| `-w` | launch `opencode web` | default mode |
| `-s` | launch `opencode serve` | overridden by the last mode flag |
| `-ll <log_location>` | Linux-side log directory | `$HOME/.log/opencode` |

Rules:

- Repeated flags use the last supplied value.
- `-w` and `-s` are mutually exclusive in intent. If both are present, the last one wins.
- Empty values for optional flags are normalized back to default behavior.
- Unknown positional arguments or unsupported flags return a non-zero exit.

## Generated Commands

### Service Launch

The service always invokes:

```powershell
C:\Windows\System32\wsl.exe [-d DISTRO] [-u USER] -- bash -l -c "<script>"
```

The generated shell script is equivalent to:

```bash
set -eu
LOG_DIR="${HOME}/.log/opencode"
PID_FILE="$LOG_DIR/agent.pid"
LOG_FILE="$LOG_DIR/agent-$(date +%F).log"
mkdir -p -- "$LOG_DIR"
trap 'rm -f -- "$PID_FILE"' EXIT
printf '%s\n' "$$" > "$PID_FILE"
export OPENCODE_SERVER_USERNAME='...'
export OPENCODE_SERVER_PASSWORD='...'
exec opencode web --hostname '127.0.0.1' --port '4096' >> "$LOG_FILE" 2>&1
```

### Graceful Stop

On stop, the service launches a second short-lived `wsl.exe` helper that runs a script equivalent to:

```bash
set -eu
LOG_DIR="${HOME}/.log/opencode"
PID_FILE="$LOG_DIR/agent.pid"
if [ ! -f "$PID_FILE" ]; then exit 0; fi
pid="$(cat "$PID_FILE" 2>/dev/null || true)"
if [ -z "$pid" ]; then exit 0; fi
kill -TERM "$pid" 2>/dev/null || true
```

If the original child is still alive after 5 seconds, the service falls back to `child.kill()`.

## Build

### Requirements

- Rust toolchain
- Windows target toolchain
- Windows machine for the final binary

### Debug Build

```powershell
cargo build --release --target x86_64-pc-windows-msvc
```

Adjust the target triple if you use a different Windows toolchain.

### Notes For Non-Windows Hosts

This repository provides a non-Windows stub `main()` so `cargo check` can still run on other platforms, but the real service implementation is compiled only for Windows.

## Manual Deployment

The repository includes [deploy-service.ps1](./deploy-service.ps1) for a ready-to-edit deployment script.

### Default Registration

```powershell
sc.exe create WslOpenCodeAgent binPath= "C:\absolute\path\wsl_opencode_agent.exe" start= auto
```

### Registration With Service Arguments

```powershell
sc.exe create WslOpenCodeAgent binPath= "\"C:\absolute\path\wsl_opencode_agent.exe\" -d arch -u wwwhynot3 -h 0.0.0.0 -w" start= auto
```

### Failure Recovery

```powershell
sc.exe failure WslOpenCodeAgent reset= 0 actions= restart/5000/restart/5000/restart/5000
```

## Example Usage

### Start `opencode web` with defaults

```powershell
sc.exe create WslOpenCodeAgent binPath= "\"C:\services\wsl_opencode_agent.exe\" -w"
```

### Start `opencode serve` with custom host, port, and credentials

```powershell
sc.exe create WslOpenCodeAgent binPath= "\"C:\services\wsl_opencode_agent.exe\" -d arch -u wwwhynot3 -h 0.0.0.0 -p 4097 -s -su admin -sp correct-horse-battery-staple -ll /home/wwwhynot3/.log/opencode"
```

## Security Notes

- `-sp` is passed through the Windows service command line. That means the password is visible in SCM configuration and process metadata.
- If that is unacceptable, move secret injection out of `binPath=` and into a different delivery mechanism.
- Log path, username, and password are shell escaped before insertion into the WSL startup script.

## Operational Notes

- The service only manages the `wsl.exe` process it created.
- It does not scan for or terminate other `wsl.exe`, `bash`, or `opencode` processes.
- Unexpected child exit is always treated as a service failure unless a user initiated stop was already recorded.
- The steady-state service path blocks on the process handle and does not poll.

## Troubleshooting

### `wsl.exe` fails to start

Verify that `C:\Windows\System32\wsl.exe` exists and the service account has permission to run WSL.

### `opencode` is not found inside WSL

Make sure `opencode` is installed in the target distro and visible from a login shell.

### Stop takes longer than expected

The service first tries `SIGTERM` and then waits up to 5 seconds before forcing termination.
