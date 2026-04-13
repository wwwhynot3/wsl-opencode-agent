use std::ffi::c_void;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::command::{WslLaunch, build_stop_launch};
use crate::config::Config;
use crate::error::{AppError, Result};

pub type SharedChild = Arc<Mutex<Option<Child>>>;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const INFINITE: u32 = 0xffff_ffff;
const WAIT_OBJECT_0: u32 = 0x0000_0000;
const WAIT_FAILED: u32 = 0xffff_ffff;
const STOP_POLL_INTERVAL: Duration = Duration::from_millis(200);

type Handle = *mut c_void;

unsafe extern "system" {
    fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
}

pub fn spawn_child(launch: &WslLaunch) -> Result<Child> {
    let mut command = Command::new(launch.program);
    command
        .args(&launch.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);

    command.spawn().map_err(AppError::from)
}

pub fn wait_and_collect_exit(child_slot: &SharedChild) -> Result<std::process::ExitStatus> {
    let handle = {
        let guard = child_slot
            .lock()
            .map_err(|_| AppError::Poisoned("child process"))?;
        let child = guard.as_ref().ok_or(AppError::ChildHandleUnavailable)?;
        child.as_raw_handle() as Handle
    };

    let wait_result = unsafe { WaitForSingleObject(handle, INFINITE) };
    if wait_result != WAIT_OBJECT_0 {
        return if wait_result == WAIT_FAILED {
            Err(AppError::Io(io::Error::last_os_error()))
        } else {
            Err(AppError::InvalidArgument(format!(
                "unexpected wait result {wait_result}"
            )))
        };
    }

    let mut guard = child_slot
        .lock()
        .map_err(|_| AppError::Poisoned("child process"))?;
    let status = guard
        .as_mut()
        .ok_or(AppError::ChildHandleUnavailable)?
        .wait()?;
    *guard = None;

    Ok(status)
}

pub fn request_stop(config: &Config, child_slot: &SharedChild, timeout: Duration) -> Result<()> {
    if child_has_exited(child_slot)? {
        return Ok(());
    }

    let stop_launch = build_stop_launch(config);
    let _ = spawn_child(&stop_launch).and_then(|mut child| child.wait().map_err(AppError::from));

    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if child_has_exited(child_slot)? {
            return Ok(());
        }
        thread::sleep(STOP_POLL_INTERVAL);
    }

    force_kill(child_slot)
}

fn child_has_exited(child_slot: &SharedChild) -> Result<bool> {
    let mut guard = child_slot
        .lock()
        .map_err(|_| AppError::Poisoned("child process"))?;

    match guard.as_mut() {
        Some(child) => Ok(child.try_wait()?.is_some()),
        None => Ok(true),
    }
}

fn force_kill(child_slot: &SharedChild) -> Result<()> {
    let mut guard = child_slot
        .lock()
        .map_err(|_| AppError::Poisoned("child process"))?;

    if let Some(child) = guard.as_mut() {
        if child.try_wait()?.is_none() {
            child.kill()?;
        }
    }

    Ok(())
}
