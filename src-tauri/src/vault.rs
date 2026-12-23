// Sealing saved passwords, cards and keys for this user of this computer.
// Windows does it by itself (DPAPI). On Linux and the Mac Seek keeps one
// random key where the system keeps passwords (the Secret Service: GNOME
// Keyring, KWallet; or the Mac's Keychain) and encrypts with that.

#[cfg(windows)]
mod imp {
    pub fn protect(data: &[u8]) -> Option<Vec<u8>> {
        dpapi(data, true)
    }

    pub fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
        dpapi(data, false)
    }

    pub fn ready() -> bool {
        true
    }

    fn dpapi(data: &[u8], seal: bool) -> Option<Vec<u8>> {
        use windows::Win32::Foundation::{LocalFree, HLOCAL};
        use windows::Win32::Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        };
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            let ok = if seal {
                CryptProtectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            } else {
                CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            };
            if ok.is_err() || out.pbData.is_null() {
                return None;
            }
            let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
            let _ = LocalFree(Some(HLOCAL(out.pbData as _)));
            Some(bytes)
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use aes_gcm::aead::{rand_core::RngCore, Aead, KeyInit, OsRng};
    use aes_gcm::{Aes256Gcm, Nonce};
    use std::sync::OnceLock;

    const MARK: &[u8] = b"SEEK1";

    /// The key, fetched once. No key (the keyring is missing, or you said no)
    /// stays "no key" until Seek restarts: with nothing readable, nothing may
    /// be written over what is already saved either.
    fn cipher() -> Option<&'static Aes256Gcm> {
        static KEY: OnceLock<Option<Aes256Gcm>> = OnceLock::new();
        KEY.get_or_init(|| {
            let key = key_from_system();
            if let Err(e) = &key {
                eprintln!("vault: {e}");
            }
            Aes256Gcm::new_from_slice(&key.ok()?).ok()
        })
        .as_ref()
    }

    pub fn ready() -> bool {
        cipher().is_some()
    }

    fn new_key() -> Vec<u8> {
        let mut k = vec![0u8; 32];
        OsRng.fill_bytes(&mut k);
        k
    }

    pub fn protect(data: &[u8]) -> Option<Vec<u8>> {
        seal(cipher()?, data)
    }

    pub fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
        open(cipher()?, data)
    }

    fn seal(c: &Aes256Gcm, data: &[u8]) -> Option<Vec<u8>> {
        let mut nonce = [0u8; 12];
        OsRng.fill_bytes(&mut nonce);
        let sealed = c.encrypt(Nonce::from_slice(&nonce), data).ok()?;
        Some([MARK, &nonce, &sealed].concat())
    }

    fn open(c: &Aes256Gcm, data: &[u8]) -> Option<Vec<u8>> {
        let rest = data.strip_prefix(MARK)?;
        let (nonce, sealed) = rest.split_at_checked(12)?;
        c.decrypt(Nonce::from_slice(nonce), sealed).ok()
    }

    /// A test copy (SEEK_DATA_DIR) keeps its key beside its data instead of in
    /// your real keyring.
    fn key_from_system() -> Result<Vec<u8>, String> {
        if cfg!(test) {
            return Ok(new_key()); // never your real keyring
        }
        if let Some(dir) = crate::bench::data_dir() {
            let file = dir.join("test-vault.key");
            if let Some(k) = std::fs::read(&file).ok().filter(|k| k.len() == 32) {
                return Ok(k);
            }
            let k = new_key();
            std::fs::write(&file, &k).map_err(|e| e.to_string())?;
            return Ok(k);
        }
        system_key()
    }

    #[cfg(target_os = "macos")]
    fn system_key() -> Result<Vec<u8>, String> {
        use security_framework::passwords::{get_generic_password, set_generic_password};
        const NOT_THERE: i32 = -25300; // errSecItemNotFound
        match get_generic_password("Seek", "Seek passwords") {
            Ok(k) if k.len() == 32 => Ok(k),
            Ok(_) => Err("the key in the Keychain isn't Seek's".into()),
            Err(e) if e.code() == NOT_THERE => {
                let k = new_key();
                set_generic_password("Seek", "Seek passwords", &k).map_err(|e| e.to_string())?;
                Ok(k)
            }
            Err(e) => Err(e.to_string()),
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn system_key() -> Result<Vec<u8>, String> {
        // Its own thread: the library's waiting must not happen on one that
        // already runs async work.
        std::thread::spawn(|| from_keyring().map_err(|e| e.to_string())).join().map_err(|_| "the keyring call failed".to_string())?
    }

    #[cfg(not(target_os = "macos"))]
    fn from_keyring() -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        use secret_service::{blocking::SecretService, EncryptionType};
        let what = std::collections::HashMap::from([("application", "app.seek.browser"), ("kind", "vault-key")]);
        let ss = SecretService::connect(EncryptionType::Dh)?;
        // Two Seeks that start for the first time together both make a key:
        // the first one counts, for both. None is ever written over.
        let saved = || -> Result<Option<Vec<u8>>, Box<dyn std::error::Error>> {
            let found = ss.search_items(what.clone())?;
            let mut items: Vec<_> = found.unlocked.into_iter().chain(found.locked).collect();
            items.sort_by_cached_key(|i| (i.get_created().unwrap_or(u64::MAX), i.item_path.to_string()));
            let Some(item) = items.first() else { return Ok(None) };
            item.unlock()?;
            let k = item.get_secret()?;
            if k.len() != 32 {
                return Err("the key in the keyring isn't Seek's".into());
            }
            Ok(Some(k))
        };
        if let Some(k) = saved()? {
            return Ok(k);
        }
        let place = ss.get_default_collection()?;
        place.unlock()?;
        let k = new_key();
        place.create_item("Seek passwords", what.clone(), &k, false, "application/octet-stream")?;
        saved()?.ok_or_else(|| "the keyring didn't keep the key".into())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn seals_and_opens() {
            let c = Aes256Gcm::new_from_slice(&new_key()).unwrap();
            let a = seal(&c, b"secret").unwrap();
            assert!(!a.windows(6).any(|w| w == b"secret"));
            assert_ne!(a, seal(&c, b"secret").unwrap());
            assert_eq!(open(&c, &a).unwrap(), b"secret");
            let other = Aes256Gcm::new_from_slice(&new_key()).unwrap();
            assert!(open(&other, &a).is_none());
            assert!(open(&c, b"SEEK1short").is_none());
            assert!(open(&c, b"").is_none());
        }
    }
}

/// Said when something can't be saved because there is no key.
pub const NOT_READY: &str = "Seek can't reach your system's password store (a keyring), so it won't save this unprotected. Unlock or install one (like GNOME Keyring or KWallet), then restart Seek.";

pub use imp::{protect, ready, unprotect};
