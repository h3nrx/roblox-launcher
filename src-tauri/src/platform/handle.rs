use windows::Win32::Foundation::{CloseHandle, HANDLE};

/// Owns a kernel handle and closes it on drop.
#[derive(Debug)]
pub struct OwnedHandle(HANDLE);

// Kernel handles are process-wide values; using one from another thread is fine.
unsafe impl Send for OwnedHandle {}
unsafe impl Sync for OwnedHandle {}

impl OwnedHandle {
    pub fn new(h: HANDLE) -> Self {
        Self(h)
    }

    pub fn raw(&self) -> HANDLE {
        self.0
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}
