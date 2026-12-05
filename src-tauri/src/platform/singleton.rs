//! Holds Roblox's single-instance mutex from our own process.
//!
//! Each Roblox client tries to become the "singleton" by creating a named mutex. When
//! another process already owns it, clients stop enforcing the one-instance rule. We
//! never touch Roblox itself, we only own the object first.
//!
//! Mutex ownership belongs to a thread, so a dedicated thread owns the handles for the
//! app's lifetime and takes requests over a channel.

use std::sync::mpsc;
use std::thread;

use serde::Serialize;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::{CreateMutexW, ReleaseMutex, WaitForSingleObject};

use super::handle::OwnedHandle;
use super::process::wait_acquired;
use super::wide;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum MutexState {
    /// We own it: multi-instance is active for this name.
    Owned,
    /// A running Roblox client owns it. Close all clients so we can take it.
    HeldByOther,
    /// The name exists as a different object type or could not be created.
    Unavailable { reason: String },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MutexStatus {
    pub name: String,
    #[serde(flatten)]
    pub state: MutexState,
}

enum Cmd {
    Acquire(Vec<String>, mpsc::Sender<Vec<MutexStatus>>),
    Release(mpsc::Sender<()>),
}

struct Held {
    name: String,
    handle: OwnedHandle,
    owned: bool,
}

pub struct SingletonHolder {
    tx: mpsc::Sender<Cmd>,
}

impl SingletonHolder {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel::<Cmd>();
        thread::Builder::new()
            .name("singleton-holder".into())
            .spawn(move || {
                let mut held: Vec<Held> = Vec::new();
                for cmd in rx {
                    match cmd {
                        Cmd::Acquire(names, reply) => {
                            let statuses = names.iter().map(|n| acquire(&mut held, n)).collect();
                            let _ = reply.send(statuses);
                        }
                        Cmd::Release(reply) => {
                            release_all(&mut held);
                            let _ = reply.send(());
                        }
                    }
                }
                release_all(&mut held);
            })
            .expect("spawn singleton thread");
        Self { tx }
    }

    pub fn acquire(&self, names: &[String]) -> Vec<MutexStatus> {
        let (reply, rx) = mpsc::channel();
        if self.tx.send(Cmd::Acquire(names.to_vec(), reply)).is_err() {
            return Vec::new();
        }
        rx.recv().unwrap_or_default()
    }

    pub fn release(&self) {
        let (reply, rx) = mpsc::channel();
        if self.tx.send(Cmd::Release(reply)).is_ok() {
            let _ = rx.recv();
        }
    }
}

fn acquire(held: &mut Vec<Held>, name: &str) -> MutexStatus {
    let status = |state| MutexStatus {
        name: name.to_string(),
        state,
    };

    if let Some(h) = held.iter_mut().find(|h| h.name == name) {
        if !h.owned {
            // The previous owner may have exited: an abandoned mutex becomes ours.
            h.owned = wait_acquired(unsafe { WaitForSingleObject(h.handle.raw(), 0) });
        }
        return status(if h.owned { MutexState::Owned } else { MutexState::HeldByOther });
    }

    let wname = wide(name);
    match unsafe { CreateMutexW(None, true, PCWSTR(wname.as_ptr())) } {
        Ok(raw) => {
            let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
            let handle = OwnedHandle::new(raw);
            let owned = !existed || wait_acquired(unsafe { WaitForSingleObject(handle.raw(), 0) });
            held.push(Held {
                name: name.to_string(),
                handle,
                owned,
            });
            status(if owned { MutexState::Owned } else { MutexState::HeldByOther })
        }
        Err(e) => status(MutexState::Unavailable {
            reason: e.message().to_string(),
        }),
    }
}

fn release_all(held: &mut Vec<Held>) {
    for h in held.drain(..) {
        if h.owned {
            unsafe {
                let _ = ReleaseMutex(h.handle.raw());
            }
        }
    }
}
