use std::sync::Mutex;
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender, TrySendError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use openmath_app::{AppError, OfficeBridgePort};
use openmath_domain::{InsertMode, OfficeContext, OfficeTarget, OmmlPayload};

const CHANNEL_CAPACITY: usize = 16;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

enum StaCommand {
    GetContext {
        target: OfficeTarget,
        reply: mpsc::Sender<Result<OfficeContext, AppError>>,
    },
    InsertOmml {
        target: OfficeTarget,
        payload: OmmlPayload,
        mode: InsertMode,
        reply: mpsc::Sender<Result<u64, AppError>>,
    },
    ReadSelectedOmml {
        target: OfficeTarget,
        reply: mpsc::Sender<Result<Option<String>, AppError>>,
    },
    UpdateSelectedOmml {
        target: OfficeTarget,
        payload: OmmlPayload,
        mode: InsertMode,
        reply: mpsc::Sender<Result<u64, AppError>>,
    },
    Shutdown,
}

/// Thread-safe handle to a dedicated Single-Threaded Apartment (STA) COM worker thread.
pub struct WindowsOfficeBridge {
    sender: SyncSender<StaCommand>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl WindowsOfficeBridge {
    /// Spawns the dedicated STA COM worker thread.
    #[must_use]
    pub fn spawn_sta() -> Self {
        let (sender, receiver) = mpsc::sync_channel::<StaCommand>(CHANNEL_CAPACITY);
        let handle = thread::Builder::new()
            .name("openmath-office-sta".to_string())
            .spawn(move || run_sta_loop(&receiver))
            .ok();

        Self {
            sender,
            handle: Mutex::new(handle),
        }
    }

    /// Gracefully shuts down the STA worker thread and uninitializes COM.
    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.handle.lock()
            && let Some(handle) = guard.take()
        {
            let _ = self.sender.send(StaCommand::Shutdown);
            let _ = handle.join();
        }
    }
}

impl Drop for WindowsOfficeBridge {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl OfficeBridgePort for WindowsOfficeBridge {
    fn get_context(&self, target: OfficeTarget) -> Result<OfficeContext, AppError> {
        let (tx, rx) = mpsc::channel();
        self.sender
            .try_send(StaCommand::GetContext { target, reply: tx })
            .map_err(|err| map_send_error(&err))?;
        rx.recv_timeout(REQUEST_TIMEOUT)
            .map_err(map_recv_error)?
    }

    fn insert_omml(
        &self,
        target: OfficeTarget,
        payload: &OmmlPayload,
        mode: InsertMode,
    ) -> Result<u64, AppError> {
        let (tx, rx) = mpsc::channel();
        self.sender
            .try_send(StaCommand::InsertOmml {
                target,
                payload: payload.clone(),
                mode,
                reply: tx,
            })
            .map_err(|err| map_send_error(&err))?;
        rx.recv_timeout(REQUEST_TIMEOUT)
            .map_err(map_recv_error)?
    }

    fn read_selected_omml(&self, target: OfficeTarget) -> Result<Option<String>, AppError> {
        let (tx, rx) = mpsc::channel();
        self.sender
            .try_send(StaCommand::ReadSelectedOmml { target, reply: tx })
            .map_err(|err| map_send_error(&err))?;
        rx.recv_timeout(REQUEST_TIMEOUT)
            .map_err(map_recv_error)?
    }

    fn update_selected_omml(
        &self,
        target: OfficeTarget,
        payload: &OmmlPayload,
        mode: InsertMode,
    ) -> Result<u64, AppError> {
        let (tx, rx) = mpsc::channel();
        self.sender
            .try_send(StaCommand::UpdateSelectedOmml {
                target,
                payload: payload.clone(),
                mode,
                reply: tx,
            })
            .map_err(|err| map_send_error(&err))?;
        rx.recv_timeout(REQUEST_TIMEOUT)
            .map_err(map_recv_error)?
    }
}

fn map_send_error<T>(err: &TrySendError<T>) -> AppError {
    match err {
        TrySendError::Full(_) => AppError::OfficeBusy,
        TrySendError::Disconnected(_) => {
            AppError::OfficeComError("Luồng STA COM không còn hoạt động".to_string())
        }
    }
}

fn map_recv_error(err: RecvTimeoutError) -> AppError {
    match err {
        RecvTimeoutError::Timeout => AppError::OfficeBusy,
        RecvTimeoutError::Disconnected => {
            AppError::OfficeComError("Luồng STA COM đã ngắt kết nối".to_string())
        }
    }
}

fn run_sta_loop(receiver: &mpsc::Receiver<StaCommand>) {
    #[cfg(windows)]
    let _com = match crate::com_dispatch::ComStaGuard::init() {
        Ok(guard) => Some(guard),
        Err(err) => {
            while let Ok(cmd) = receiver.recv() {
                match cmd {
                    StaCommand::GetContext { reply, .. } => {
                        let _ = reply.send(Err(err.clone()));
                    }
                    StaCommand::InsertOmml { reply, .. }
                    | StaCommand::UpdateSelectedOmml { reply, .. } => {
                        let _ = reply.send(Err(err.clone()));
                    }
                    StaCommand::ReadSelectedOmml { reply, .. } => {
                        let _ = reply.send(Err(err.clone()));
                    }
                    StaCommand::Shutdown => break,
                }
            }
            return;
        }
    };

    while let Ok(cmd) = receiver.recv() {
        match cmd {
            StaCommand::GetContext { target, reply } => {
                let _ = reply.send(execute_get_context(target));
            }
            StaCommand::InsertOmml {
                target,
                payload,
                mode,
                reply,
            } => {
                let start = Instant::now();
                let res = execute_insert_omml(target, &payload, mode).map(|()| {
                    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
                });
                let _ = reply.send(res);
            }
            StaCommand::ReadSelectedOmml { target, reply } => {
                let _ = reply.send(execute_read_selected_omml(target));
            }
            StaCommand::UpdateSelectedOmml {
                target,
                payload,
                mode,
                reply,
            } => {
                let start = Instant::now();
                let res = execute_update_selected_omml(target, &payload, mode).map(|()| {
                    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
                });
                let _ = reply.send(res);
            }
            StaCommand::Shutdown => break,
        }
    }
}

#[cfg(windows)]
fn execute_get_context(target: OfficeTarget) -> Result<OfficeContext, AppError> {
    crate::com_dispatch::get_office_context(target)
}

#[cfg(not(windows))]
#[allow(clippy::unnecessary_wraps)]
fn execute_get_context(_target: OfficeTarget) -> Result<OfficeContext, AppError> {
    Ok(OfficeContext::default())
}

#[cfg(windows)]
fn execute_insert_omml(
    target: OfficeTarget,
    payload: &OmmlPayload,
    mode: InsertMode,
) -> Result<(), AppError> {
    crate::com_dispatch::insert_omml(target, payload, mode)
}

#[cfg(not(windows))]
fn execute_insert_omml(
    _target: OfficeTarget,
    _payload: &OmmlPayload,
    _mode: InsertMode,
) -> Result<(), AppError> {
    Err(AppError::OfficeNotRunning)
}

#[cfg(windows)]
fn execute_read_selected_omml(target: OfficeTarget) -> Result<Option<String>, AppError> {
    crate::com_dispatch::read_selected_omml(target)
}

#[cfg(not(windows))]
#[allow(clippy::unnecessary_wraps)]
fn execute_read_selected_omml(_target: OfficeTarget) -> Result<Option<String>, AppError> {
    Ok(None)
}

#[cfg(windows)]
fn execute_update_selected_omml(
    target: OfficeTarget,
    payload: &OmmlPayload,
    mode: InsertMode,
) -> Result<(), AppError> {
    crate::com_dispatch::update_selected_omml(target, payload, mode)
}

#[cfg(not(windows))]
fn execute_update_selected_omml(
    _target: OfficeTarget,
    _payload: &OmmlPayload,
    _mode: InsertMode,
) -> Result<(), AppError> {
    Err(AppError::OfficeNotRunning)
}
