use std::ffi::OsString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows_service::define_windows_service;
use windows_service::service::{
    ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus, ServiceType,
};
use windows_service::service_control_handler::{
    self, ServiceControlHandlerResult, ServiceStatusHandle,
};
use windows_service::service_dispatcher;

use crate::command::build_service_launch;
use crate::config::Config;
use crate::error::{AppError, Result};
use crate::process::{self, SharedChild};

pub const SERVICE_NAME: &str = "WslOpenCodeAgent";

const START_WAIT_HINT: Duration = Duration::from_secs(10);
const STOP_WAIT_HINT: Duration = Duration::from_secs(5);

type SharedStatusHandle = Arc<Mutex<Option<ServiceStatusHandle>>>;

define_windows_service!(ffi_service_main, service_main);

pub fn start() -> Result<()> {
    service_dispatcher::start(SERVICE_NAME, ffi_service_main).map_err(AppError::from)
}

fn service_main(_arguments: Vec<OsString>) {
    if run_service().is_err() {
        std::process::exit(1);
    }
}

fn run_service() -> Result<()> {
    let config = Config::from_env()?;
    let launch = build_service_launch(&config);
    let child_slot: SharedChild = Arc::new(Mutex::new(None));
    let stop_requested = Arc::new(AtomicBool::new(false));
    let shutdown_started = Arc::new(AtomicBool::new(false));
    let status_slot: SharedStatusHandle = Arc::new(Mutex::new(None));

    let handler_config = config.clone();
    let handler_child = Arc::clone(&child_slot);
    let handler_stop_requested = Arc::clone(&stop_requested);
    let handler_shutdown_started = Arc::clone(&shutdown_started);
    let handler_status_slot = Arc::clone(&status_slot);

    let event_handler = move |control_event| match control_event {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            handler_stop_requested.store(true, Ordering::SeqCst);
            let _ = update_service_status(
                &handler_status_slot,
                ServiceState::StopPending,
                ServiceControlAccept::empty(),
                0,
                STOP_WAIT_HINT,
            );

            if handler_shutdown_started
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
            {
                let child = Arc::clone(&handler_child);
                let config = handler_config.clone();

                std::thread::spawn(move || {
                    let _ = process::request_stop(&config, &child, STOP_WAIT_HINT);
                });
            }

            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    };

    let status_handle =
        service_control_handler::register(SERVICE_NAME, event_handler).map_err(AppError::from)?;
    {
        let mut guard = status_slot
            .lock()
            .map_err(|_| AppError::Poisoned("service status"))?;
        *guard = Some(status_handle);
    }

    update_service_status(
        &status_slot,
        ServiceState::StartPending,
        ServiceControlAccept::empty(),
        0,
        START_WAIT_HINT,
    )?;

    let child = match process::spawn_child(&launch) {
        Ok(child) => child,
        Err(error) => {
            let _ = update_service_status(
                &status_slot,
                ServiceState::Stopped,
                ServiceControlAccept::empty(),
                1,
                Duration::ZERO,
            );
            return Err(error);
        }
    };

    {
        let mut guard = child_slot
            .lock()
            .map_err(|_| AppError::Poisoned("child process"))?;
        *guard = Some(child);
    }

    if stop_requested.load(Ordering::SeqCst) {
        let _ = process::request_stop(&config, &child_slot, STOP_WAIT_HINT);
    } else {
        update_service_status(
            &status_slot,
            ServiceState::Running,
            ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
            0,
            Duration::ZERO,
        )?;
    }

    let exit_status = match process::wait_and_collect_exit(&child_slot) {
        Ok(status) => status,
        Err(error) => {
            let _ = update_service_status(
                &status_slot,
                ServiceState::Stopped,
                ServiceControlAccept::empty(),
                1,
                Duration::ZERO,
            );
            return Err(error);
        }
    };

    if stop_requested.load(Ordering::SeqCst) {
        update_service_status(
            &status_slot,
            ServiceState::Stopped,
            ServiceControlAccept::empty(),
            0,
            Duration::ZERO,
        )?;
        return Ok(());
    }

    let _ = update_service_status(
        &status_slot,
        ServiceState::Stopped,
        ServiceControlAccept::empty(),
        1,
        Duration::ZERO,
    );

    Err(AppError::ChildExitedUnexpectedly(exit_status.code()))
}

fn update_service_status(
    status_slot: &SharedStatusHandle,
    current_state: ServiceState,
    controls_accepted: ServiceControlAccept,
    exit_code: u32,
    wait_hint: Duration,
) -> Result<()> {
    let guard = status_slot
        .lock()
        .map_err(|_| AppError::Poisoned("service status"))?;
    let handle = guard.as_ref().ok_or(AppError::ServiceStatusUnavailable)?;

    let checkpoint = match current_state {
        ServiceState::StartPending | ServiceState::StopPending => 1,
        _ => 0,
    };

    let status = ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state,
        controls_accepted,
        exit_code: ServiceExitCode::Win32(exit_code),
        checkpoint,
        wait_hint,
        process_id: None,
    };

    handle.set_service_status(status).map_err(AppError::from)
}
