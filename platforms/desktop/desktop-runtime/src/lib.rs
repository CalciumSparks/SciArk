//! Pure Rust desktop client runtime services ported from `SciArk.NativeCore` (Stage 1 of C#
//! removal). None of these modules touch SQLite (`sciark.db`); they handle OS key storage,
//! client-side model calls, local agent CLI execution, compute-job subprocess execution,
//! data-directory preferences, and verified release downloads.

pub mod compute_jobs;
pub mod data_dir;
pub mod lan;
pub mod local_cli;
pub mod model_gateway;
pub mod model_policy;
pub mod model_vault;
pub mod update_rules;
pub mod window_sizing;

use std::sync::atomic::{compiler_fence, Ordering};

/// Best-effort volatile zeroing for plaintext keys, entropy, and response buffers.
pub fn zero_bytes(buf: &mut [u8]) {
    for byte in buf.iter_mut() {
        // SAFETY: `byte` is a valid, aligned, uniquely borrowed mutable reference.
        unsafe {
            std::ptr::write_volatile(byte, 0);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

/// Encode bytes as lowercase hexadecimal without adding an external `hex` dependency.
pub fn hex_lower(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(DIGITS[(b >> 4) as usize] as char);
        out.push(DIGITS[(b & 0x0f) as usize] as char);
    }
    out
}

/// Atomic-ish replace on both Unix and Windows (handles `AlreadyExists` when replacing on Windows).
pub(crate) fn replace_file(
    tmp_path: &std::path::Path,
    dest_path: &std::path::Path,
) -> std::io::Result<()> {
    match std::fs::rename(tmp_path, dest_path) {
        Ok(()) => Ok(()),
        Err(err) if dest_path.exists() && cfg!(windows) => {
            std::fs::remove_file(dest_path)?;
            std::fs::rename(tmp_path, dest_path).map_err(|_| err)
        }
        Err(err) => Err(err),
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, OnceLock};
    use uuid::Uuid;

    /// Serialize tests that mutate process-global environment variables.
    pub fn env_lock() -> std::sync::MutexGuard<'static, ()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    pub struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        pub fn new(prefix: &str) -> Self {
            let path = std::env::temp_dir().join(format!("sciark-{prefix}-{}", Uuid::new_v4()));
            std::fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }

        pub fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}
