//! Per-profile OS-protected key vault ported from `SciArk.NativeCore/ModelKeyVault.cs`.
//!
//! Byte-compatible with WinUI 3 on Windows:
//! - Directory: `%LOCALAPPDATA%\SciArk\model-keys` (override via `SCIARK_MODEL_KEY_DIR`)
//! - Binding string: `"SciArk.ModelKey.v1\n{id.len()}:{id}\n{origin.len()}:{origin}"`
//! - Filename: `<sha256_hex(binding)>.bin`
//! - DPAPI scope: `CurrentUser` (no `CRYPTPROTECT_LOCAL_MACHINE`), entropy = `sha256(binding)`.

use crate::model_policy::normalize_origin;
use crate::{data_dir, hex_lower, replace_file, zero_bytes};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const MAX_KEY_LENGTH: usize = 8192;
pub const MAX_PROFILE_ID_LENGTH: usize = 256;
pub const BINDING_PREFIX: &str = "SciArk.ModelKey.v1\n";
pub const KEY_DIR_OVERRIDE_VAR: &str = "SCIARK_MODEL_KEY_DIR";

/// Abstraction over OS secret protection so unit tests can verify binding & zeroing cross-platform.
pub trait KeyCipher: Send + Sync {
    fn protect(&self, plaintext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String>;
    fn unprotect(&self, ciphertext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String>;
}

/// Platform DPAPI cipher on Windows; honest failure elsewhere.
#[derive(Debug, Default, Clone, Copy)]
pub struct PlatformKeyCipher;

impl KeyCipher for PlatformKeyCipher {
    #[cfg(windows)]
    fn protect(&self, plaintext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{LocalFree, HLOCAL};
        use windows::Win32::Security::Cryptography::{
            CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        };

        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(plaintext.len())
                .map_err(|_| "密钥过长，无法使用 DPAPI 加密。".to_string())?,
            pbData: plaintext.as_ptr() as *mut u8,
        };
        let entropy_blob = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(entropy.len()).unwrap_or(0),
            pbData: entropy.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();

        // SAFETY: `in_blob` and `entropy_blob` reference valid slices for the duration of the
        // call, and `out_blob` is owned by Windows and released via `LocalFree` after copying.
        let res = unsafe {
            CryptProtectData(
                &in_blob,
                PCWSTR::null(),
                Some(&entropy_blob),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if res.is_err() {
            return Err("加密模型 API 密钥失败（DPAPI CurrentUser）。".to_string());
        }

        let result = if !out_blob.pbData.is_null() && out_blob.cbData > 0 {
            let slice = unsafe {
                std::slice::from_raw_parts_mut(out_blob.pbData, out_blob.cbData as usize)
            };
            let copied = slice.to_vec();
            zero_bytes(slice);
            copied
        } else {
            Vec::new()
        };
        if !out_blob.pbData.is_null() {
            unsafe {
                let _ = LocalFree(Some(HLOCAL(out_blob.pbData as _)));
            }
        }
        Ok(result)
    }

    #[cfg(not(windows))]
    fn protect(&self, _plaintext: &[u8], _entropy: &[u8]) -> Result<Vec<u8>, String> {
        Err("DPAPI 仅在 Windows 上可用，密钥未保存。".to_string())
    }

    #[cfg(windows)]
    fn unprotect(&self, ciphertext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
        use windows::Win32::Foundation::{LocalFree, HLOCAL};
        use windows::Win32::Security::Cryptography::{
            CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        };

        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(ciphertext.len())
                .map_err(|_| "密钥密文过长，无法解密。".to_string())?,
            pbData: ciphertext.as_ptr() as *mut u8,
        };
        let entropy_blob = CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(entropy.len()).unwrap_or(0),
            pbData: entropy.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();

        // SAFETY: `in_blob` and `entropy_blob` reference valid slices for the duration of the
        // call, and `out_blob` is owned by Windows and released via `LocalFree` after copying.
        let res = unsafe {
            CryptUnprotectData(
                &in_blob,
                None,
                Some(&entropy_blob),
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if res.is_err() {
            return Err(
                "无法解密本机保存的模型 API 密钥（可能属于其他 Windows 用户、配置来源已变化或文件损坏）。"
                    .to_string(),
            );
        }

        let result = if !out_blob.pbData.is_null() && out_blob.cbData > 0 {
            let slice = unsafe {
                std::slice::from_raw_parts_mut(out_blob.pbData, out_blob.cbData as usize)
            };
            let copied = slice.to_vec();
            zero_bytes(slice);
            copied
        } else {
            Vec::new()
        };
        if !out_blob.pbData.is_null() {
            unsafe {
                let _ = LocalFree(Some(HLOCAL(out_blob.pbData as _)));
            }
        }
        Ok(result)
    }

    #[cfg(not(windows))]
    fn unprotect(&self, _ciphertext: &[u8], _entropy: &[u8]) -> Result<Vec<u8>, String> {
        Err("DPAPI 仅在 Windows 上可用，无法读取密钥。".to_string())
    }
}

/// Human-readable storage description matching WinUI.
pub fn describe_storage() -> &'static str {
    "DPAPI · CurrentUser · profileId + origin"
}

/// Default key directory (`SCIARK_MODEL_KEY_DIR` or `%LOCALAPPDATA%\SciArk\model-keys`).
pub fn default_key_directory() -> Result<PathBuf, String> {
    if let Ok(override_dir) = std::env::var(KEY_DIR_OVERRIDE_VAR) {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    Ok(data_dir::local_app_data_dir()
        .join("SciArk")
        .join("model-keys"))
}

/// Compute the exact WinUI-compatible `(file_path, entropy)` tuple for `(profileId, origin)`.
pub fn resolve_binding(
    dir: &Path,
    profile_id: &str,
    base_url: &str,
) -> Result<(PathBuf, [u8; 32]), String> {
    let normalized_id = profile_id.trim();
    if normalized_id.is_empty() {
        return Err("profileId 不能为空。".to_string());
    }
    if normalized_id.chars().count() > MAX_PROFILE_ID_LENGTH {
        return Err("profileId 过长。".to_string());
    }
    let origin = normalize_origin(base_url)?;

    let mut binding_bytes = format!(
        "{BINDING_PREFIX}{}:{}\n{}:{}",
        normalized_id.len(),
        normalized_id,
        origin.len(),
        origin
    )
    .into_bytes();

    let digest_arr: [u8; 32] = {
        let hash = Sha256::digest(&binding_bytes);
        let mut out = [0u8; 32];
        out.copy_from_slice(&hash);
        out
    };
    zero_bytes(&mut binding_bytes);

    let file_path = dir.join(format!("{}.bin", hex_lower(&digest_arr)));
    Ok((file_path, digest_arr))
}

fn validate_api_key(api_key: &str) -> Result<String, String> {
    let normalized = api_key.trim();
    if normalized.is_empty() {
        return Err("API 密钥为空，未保存。".to_string());
    }
    if normalized.chars().count() > MAX_KEY_LENGTH || normalized.chars().any(char::is_control) {
        return Err("API 密钥格式无效（过长或包含控制字符），未保存。".to_string());
    }
    Ok(normalized.to_string())
}

pub struct ModelKeyVault<C: KeyCipher = PlatformKeyCipher> {
    dir: PathBuf,
    cipher: C,
}

impl ModelKeyVault<PlatformKeyCipher> {
    pub fn default_vault() -> Result<Self, String> {
        Ok(Self {
            dir: default_key_directory()?,
            cipher: PlatformKeyCipher,
        })
    }
}

impl<C: KeyCipher> ModelKeyVault<C> {
    pub fn new(dir: PathBuf, cipher: C) -> Self {
        Self { dir, cipher }
    }

    pub fn save_key(&self, profile_id: &str, base_url: &str, api_key: &str) -> Result<(), String> {
        let normalized = validate_api_key(api_key)?;
        let (path, mut entropy) = resolve_binding(&self.dir, profile_id, base_url)?;
        let mut plaintext = normalized.into_bytes();
        let mut ciphertext_res = self.cipher.protect(&plaintext, &entropy);
        zero_bytes(&mut plaintext);

        let write_result = match ciphertext_res.as_mut() {
            Ok(ciphertext) => {
                let res = write_atomic(&path, ciphertext);
                zero_bytes(ciphertext);
                res
            }
            Err(err) => Err(err.clone()),
        };
        zero_bytes(&mut entropy);
        write_result
    }

    /// Load and decrypt the key bound to `(profileId, origin)`. Returns `Ok(None)` when absent.
    pub fn load_key(&self, profile_id: &str, base_url: &str) -> Result<Option<String>, String> {
        let (path, mut entropy) = resolve_binding(&self.dir, profile_id, base_url)?;
        if !path.exists() {
            zero_bytes(&mut entropy);
            return Ok(None);
        }
        let mut ciphertext = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(err) => {
                zero_bytes(&mut entropy);
                return Err(format!("读取本机模型 API 密钥失败：{err}"));
            }
        };
        let decrypted = self.cipher.unprotect(&ciphertext, &entropy);
        zero_bytes(&mut ciphertext);
        zero_bytes(&mut entropy);

        let mut plaintext = decrypted?;
        let parsed = std::str::from_utf8(&plaintext)
            .map(|s| s.trim().to_string())
            .map_err(|_| "本机保存的模型 API 密钥格式无效。".to_string());
        zero_bytes(&mut plaintext);

        let value = parsed?;
        if value.is_empty() {
            return Err("本机保存的模型 API 密钥为空或无法识别。".to_string());
        }
        if value.chars().count() > MAX_KEY_LENGTH || value.chars().any(char::is_control) {
            return Err("本机保存的模型 API 密钥格式无效。".to_string());
        }
        Ok(Some(value))
    }

    pub fn clear_key(&self, profile_id: &str, base_url: &str) -> Result<(), String> {
        let (path, mut entropy) = resolve_binding(&self.dir, profile_id, base_url)?;
        zero_bytes(&mut entropy);
        if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("清除模型 API 密钥失败：{e}"))?;
        }
        Ok(())
    }

    pub fn has_key(&self, profile_id: &str, base_url: &str) -> bool {
        let Ok((path, mut entropy)) = resolve_binding(&self.dir, profile_id, base_url) else {
            return false;
        };
        zero_bytes(&mut entropy);
        path.exists()
    }
}

fn write_atomic(dest: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("保存模型 API 密钥失败：{e}"))?;
    }
    let tmp = dest.with_file_name(format!(
        "{}.{}.tmp",
        dest.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("key.bin"),
        Uuid::new_v4().simple()
    ));
    if let Err(err) = fs::write(&tmp, data) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("保存模型 API 密钥失败：{err}"));
    }
    if let Err(err) = replace_file(&tmp, dest) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("保存模型 API 密钥失败：{err}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    struct XorEntropyCipher;

    impl KeyCipher for XorEntropyCipher {
        fn protect(&self, plaintext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
            Ok(plaintext
                .iter()
                .enumerate()
                .map(|(i, b)| b ^ entropy[i % entropy.len()] ^ 0xA5)
                .collect())
        }

        fn unprotect(&self, ciphertext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
            self.protect(ciphertext, entropy)
        }
    }

    #[test]
    fn binding_matches_winui_format_and_path_changes_preserve_key() {
        let tmp = TempDir::new("vault-binding");
        let (p1, e1) =
            resolve_binding(tmp.path(), "prof-1", "https://api.openai.com/v1").expect("bind 1");
        let (p2, e2) = resolve_binding(tmp.path(), "prof-1", "https://api.openai.com/v2/custom")
            .expect("bind 2");
        let (p3, e3) =
            resolve_binding(tmp.path(), "prof-1", "https://api.deepseek.com/v1").expect("bind 3");
        let (p4, _) = resolve_binding(tmp.path(), "prof-1", "https://api.openai.com:8443/v1")
            .expect("bind 4");

        assert_eq!(p1, p2);
        assert_eq!(e1, e2);
        assert_ne!(p1, p3);
        assert_ne!(e1, e3);
        assert_ne!(p1, p4);

        let expected = hex_lower(&Sha256::digest(
            b"SciArk.ModelKey.v1\n6:prof-1\n26:https://api.openai.com:443",
        ));
        assert_eq!(
            p1.file_name().unwrap().to_string_lossy(),
            format!("{expected}.bin")
        );
    }

    #[test]
    fn round_trip_isolation_and_no_plaintext_on_disk() {
        let tmp = TempDir::new("vault-rt");
        let vault = ModelKeyVault::new(tmp.path().to_path_buf(), XorEntropyCipher);
        let secret = "sk-test-secret-123456";

        assert!(!vault.has_key("p1", "https://api.openai.com/v1"));
        assert_eq!(
            vault.load_key("p1", "https://api.openai.com/v1").unwrap(),
            None
        );

        vault
            .save_key("p1", "https://api.openai.com/v1", secret)
            .expect("save");
        assert!(vault.has_key("p1", "https://api.openai.com/v1"));
        // Same origin, different path still resolves the key.
        assert_eq!(
            vault
                .load_key("p1", "https://api.openai.com/v2/beta")
                .unwrap()
                .as_deref(),
            Some(secret)
        );
        // Different host/port/scheme cannot see the key.
        assert!(!vault.has_key("p1", "https://evil.example.com/v1"));
        assert!(!vault.has_key("p1", "https://api.openai.com:8443/v1"));
        assert!(!vault.has_key("p2", "https://api.openai.com/v1"));

        // Ciphertext on disk does not contain plaintext.
        let (path, _) = resolve_binding(tmp.path(), "p1", "https://api.openai.com/v1").unwrap();
        let disk = fs::read(&path).unwrap();
        assert!(!disk.windows(secret.len()).any(|w| w == secret.as_bytes()));

        vault
            .clear_key("p1", "https://api.openai.com/v1")
            .expect("clear");
        assert!(!vault.has_key("p1", "https://api.openai.com/v1"));
    }

    #[test]
    fn rejects_control_chars_and_overlong_keys() {
        let tmp = TempDir::new("vault-invalid");
        let vault = ModelKeyVault::new(tmp.path().to_path_buf(), XorEntropyCipher);
        assert!(vault
            .save_key("p1", "https://api.openai.com/v1", "sk-bad\nkey")
            .is_err());
        assert!(vault
            .save_key("p1", "https://api.openai.com/v1", "   ")
            .is_err());
        assert!(vault
            .save_key(
                "p1",
                "https://api.openai.com/v1",
                &"x".repeat(MAX_KEY_LENGTH + 1)
            )
            .is_err());
    }

    #[cfg(windows)]
    #[test]
    fn windows_dpapi_real_round_trip() {
        let tmp = TempDir::new("vault-win-dpapi");
        let vault = ModelKeyVault::new(tmp.path().to_path_buf(), PlatformKeyCipher);
        let secret = "sk-dpapi-real-roundtrip-987654";

        vault
            .save_key("win-prof", "https://api.openai.com/v1", secret)
            .expect("dpapi save");
        let (path, wrong_entropy) =
            resolve_binding(tmp.path(), "other-prof", "https://api.openai.com/v1").unwrap();
        let _ = path;
        let (real_path, _) =
            resolve_binding(tmp.path(), "win-prof", "https://api.openai.com/v1").unwrap();
        let ciphertext = fs::read(&real_path).unwrap();
        assert!(!ciphertext
            .windows(secret.len())
            .any(|w| w == secret.as_bytes()));
        assert!(PlatformKeyCipher
            .unprotect(&ciphertext, &wrong_entropy)
            .is_err());

        assert_eq!(
            vault
                .load_key("win-prof", "https://api.openai.com/v2")
                .unwrap()
                .as_deref(),
            Some(secret)
        );
        vault
            .clear_key("win-prof", "https://api.openai.com/v1")
            .expect("dpapi clear");
    }
}
