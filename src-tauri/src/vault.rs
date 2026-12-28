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

    /// The Mac lets only the very program that made an item in the Keychain
    /// read it. Without a paid Apple signature a new version counts as another
    /// program, and you'd have to type your Mac's password after every update,
    /// at every start until you pick "Always allow". So there is a second item
    /// with the same key that always belongs to the version in use: the old
    /// version hands the key to the new one (hand_over), or you say yes once
    /// and it is made then.
    #[cfg(target_os = "macos")]
    fn system_key() -> Result<Vec<u8>, String> {
        use security_framework::passwords::get_generic_password;
        const NOT_THERE: i32 = -25300; // errSecItemNotFound
        if let Some(k) = quietly(MINE) {
            return Ok(k);
        }
        // The first one ever made. It is never changed or removed: if all else
        // fails, your passwords can still be opened with it.
        match get_generic_password(SERVICE, FIRST) {
            Ok(k) if k.len() == 32 => {
                if let Err(e) = keep(&k) {
                    eprintln!("vault: {e}");
                }
                Ok(k)
            }
            Ok(_) => Err("the key in the Keychain isn't Seek's".into()),
            Err(e) if e.code() == NOT_THERE => {
                let k = new_key();
                security_framework::passwords::set_generic_password(SERVICE, FIRST, &k).map_err(|e| e.to_string())?;
                Ok(k)
            }
            Err(e) => Err(e.to_string()),
        }
    }

    #[cfg(target_os = "macos")]
    const SERVICE: &str = "Seek";
    #[cfg(target_os = "macos")]
    const FIRST: &str = "Seek passwords";
    #[cfg(target_os = "macos")]
    const MINE: &str = "Seek passwords (this version)";

    /// The key in an item, if macOS gives it without asking you anything.
    #[cfg(target_os = "macos")]
    fn quietly(account: &str) -> Option<Vec<u8>> {
        let _quiet = security_framework::os::macos::keychain::SecKeychain::disable_user_interaction().ok()?;
        security_framework::passwords::get_generic_password(SERVICE, account).ok().filter(|k| k.len() == 32)
    }

    /// Makes this version's own item. The old one goes first: changed, it would
    /// still belong to the version that made it.
    #[cfg(target_os = "macos")]
    fn keep(key: &[u8]) -> Result<(), String> {
        use security_framework::passwords::{delete_generic_password, set_generic_password};
        let _ = delete_generic_password(SERVICE, MINE);
        set_generic_password(SERVICE, MINE, key).map_err(|e| e.to_string())
    }

    /// After an update: gives the key to the new Seek, already in its place, so
    /// macOS doesn't ask for your password. It goes through a pipe between the
    /// two and nowhere else. Failing is fine: then macOS asks, once.
    #[cfg(target_os = "macos")]
    pub fn hand_over(new: &std::path::Path) {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let Some(key) = quietly(MINE).or_else(|| quietly(FIRST)) else { return };
        let Ok(mut child) = Command::new(new).arg(super::TAKE_KEY).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return };
        if let Some(mut to) = child.stdin.take() {
            let _ = to.write_all(&key);
        }
        // A version that doesn't know this would just start.
        for _ in 0..50 {
            match child.try_wait() {
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
                Ok(Some(done)) => return eprintln!("vault: handed over, {done}"),
                Err(_) => break,
            }
        }
        let _ = child.kill();
        let _ = child.wait();
    }

    /// The new version's side of it (`seek --take-key`, main.rs).
    #[cfg(target_os = "macos")]
    pub fn take_key() -> bool {
        use security_framework::os::macos::keychain::SecKeychain;
        use std::io::Read;
        let Ok(_quiet) = SecKeychain::disable_user_interaction() else { return false };
        let mut key = Vec::new();
        std::io::stdin().take(64).read_to_end(&mut key).is_ok() && key.len() == 32 && keep(&key).is_ok()
    }

    /// For .github/workflows/mac-update.yml: which items this Seek can read
    /// without a question.
    #[cfg(all(debug_assertions, target_os = "macos"))]
    pub fn try_keys() -> String {
        format!("own: {}, first: {}", quietly(MINE).is_some(), quietly(FIRST).is_some())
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

/// How a Seek is started that only has to take the key from the one before it.
#[cfg(target_os = "macos")]
pub const TAKE_KEY: &str = "--take-key";

#[cfg(all(debug_assertions, target_os = "macos"))]
pub use imp::try_keys;
#[cfg(target_os = "macos")]
pub use imp::{hand_over, take_key};
pub use imp::{protect, ready, unprotect};
