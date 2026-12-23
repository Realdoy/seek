// Is a downloaded extension really from the Chrome Web Store? Every file the
// store hands out (".crx", version 3) is signed by Google over the extension's
// ID and all of its contents. Chrome checks the same signature.

use p256::ecdsa::{signature::Verifier, DerSignature, VerifyingKey};
use p256::pkcs8::DecodePublicKey;
use sha2::{Digest, Sha256};

/// Fingerprint of the store's key (Chromium: crx_verifier.cc, kPublisherKeyHash).
const STORE_KEY: [u8; 32] = [
    0x61, 0xf7, 0xf2, 0xa6, 0xbf, 0xcf, 0x74, 0xcd, 0x0b, 0xc1, 0xfe, 0x24, 0x97, 0xcc, 0x9b, 0x04, 0x25, 0x4c, 0x65, 0x8f, 0x79, 0xf2, 0x14, 0x53, 0x92,
    0x86, 0x7e, 0xa8, 0x36, 0x63, 0x67, 0xcf,
];

const BROKEN: &str = "The extension's file is broken.";

/// The parts of a protobuf message that hold bytes: (number, contents).
fn fields(mut b: &[u8]) -> Option<Vec<(u64, &[u8])>> {
    fn number(b: &mut &[u8]) -> Option<u64> {
        let mut n = 0u64;
        for i in 0..10 {
            let (first, rest) = b.split_first()?;
            *b = rest;
            n |= u64::from(first & 0x7f).checked_shl(7 * i)?;
            if first & 0x80 == 0 {
                return Some(n);
            }
        }
        None
    }
    let mut out = vec![];
    while !b.is_empty() {
        let key = number(&mut b)?;
        match key & 7 {
            0 => drop(number(&mut b)?),
            2 => {
                let len = usize::try_from(number(&mut b)?).ok()?;
                out.push((key >> 3, b.get(..len)?));
                b = &b[len..];
            }
            _ => return None,
        }
    }
    Some(out)
}

/// "a" to "p" for each half byte: how Chrome writes an extension's ID.
fn letters(id: &[u8]) -> String {
    id.iter().flat_map(|b| [b >> 4, b & 15]).map(|n| (b'a' + n) as char).collect()
}

/// The zip inside a .crx that the Web Store signed as extension `id`.
pub fn opened<'a>(crx: &'a [u8], id: &str) -> Result<&'a [u8], String> {
    signed_by(crx, id, &STORE_KEY)
}

fn signed_by<'a>(crx: &'a [u8], id: &str, key: &[u8; 32]) -> Result<&'a [u8], String> {
    if crx.get(..4) != Some(b"Cr24") {
        return Err("That isn't an extension file (the Web Store may not have it).".into());
    }
    let u32_at = |i: usize| crx.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if u32_at(4) != Some(3) {
        return Err("Unknown extension file version.".into());
    }
    let end = u32_at(8).and_then(|n| n.checked_add(12)).ok_or(BROKEN)?;
    let (header, zip) = (crx.get(12..end).ok_or(BROKEN)?, &crx[end..]);
    let header = fields(header).ok_or(BROKEN)?;
    let signed = header.iter().find(|f| f.0 == 10000).ok_or(BROKEN)?.1;
    let about = fields(signed).and_then(|f| f.into_iter().find(|f| f.0 == 1)).ok_or(BROKEN)?.1;
    if letters(about) != id {
        return Err("The Web Store sent another extension than the one asked for, so nothing was added.".into());
    }
    let mut message = b"CRX3 SignedData\0".to_vec();
    message.extend((signed.len() as u32).to_le_bytes());
    message.extend(signed);
    message.extend(zip);
    let good = header.iter().filter(|f| f.0 == 3).any(|(_, proof)| {
        let Some(proof) = fields(proof) else { return false };
        let part = |n| proof.iter().find(|f| f.0 == n).map(|f| f.1);
        let (Some(public), Some(signature)) = (part(1), part(2)) else { return false };
        if Sha256::digest(public).as_slice() != key {
            return false;
        }
        let (Ok(public), Ok(signature)) = (VerifyingKey::from_public_key_der(public), DerSignature::try_from(signature)) else { return false };
        public.verify(&message, &signature).is_ok()
    });
    if good { Ok(zip) } else { Err("This file isn't signed by the Chrome Web Store, so it wasn't added.".into()) }
}

/// Is version `a` newer than `b`? ("1.10" is newer than "1.9")
pub fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| v.split('.').map(|n| n.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    let (mut a, mut b) = (parts(a), parts(b));
    let len = a.len().max(b.len());
    a.resize(len, 0);
    b.resize(len, 0);
    a > b
}

/// The version the store's answer to "is there a newer one?" names, if any.
pub fn offered(answer: &str) -> Option<String> {
    let check = answer.split("<updatecheck").nth(1)?.split('>').next()?;
    let value = |name: &str| check.split(&format!(" {name}=\"")).nth(1)?.split('"').next().map(String::from);
    if value("status").as_deref() != Some("ok") {
        return None;
    }
    value("version").filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::{signature::Signer, SigningKey};
    use p256::pkcs8::EncodePublicKey;

    fn field(n: u64, b: &[u8]) -> Vec<u8> {
        let number = |mut n: u64| {
            let mut v = vec![];
            while n > 127 {
                v.push(n as u8 | 128);
                n >>= 7;
            }
            v.push(n as u8);
            v
        };
        [number(n << 3 | 2), number(b.len() as u64), b.to_vec()].concat()
    }

    fn made(id: &[u8; 16], zip: &[u8]) -> (Vec<u8>, [u8; 32]) {
        let key = SigningKey::from_slice(&[7; 32]).unwrap();
        let public = p256::PublicKey::from(key.verifying_key()).to_public_key_der().unwrap().as_bytes().to_vec();
        let signed = field(1, id);
        let message = [b"CRX3 SignedData\0".as_slice(), &(signed.len() as u32).to_le_bytes(), &signed, zip].concat();
        let signature: DerSignature = key.sign(&message);
        let proof = [field(1, &public), field(2, signature.as_bytes())].concat();
        let header = [field(3, &proof), field(10000, &signed)].concat();
        let crx = [b"Cr24".as_slice(), &3u32.to_le_bytes(), &(header.len() as u32).to_le_bytes(), &header, zip].concat();
        (crx, Sha256::digest(&public).into())
    }

    #[test]
    fn only_what_the_store_signed_opens() {
        let (crx, key) = made(&[0x33; 16], b"the zip");
        let id = "d".repeat(32);
        assert_eq!(signed_by(&crx, &id, &key), Ok(b"the zip".as_slice()));
        // Another extension, another key, a changed file, a cut one.
        assert!(signed_by(&crx, &"e".repeat(32), &key).is_err());
        assert!(opened(&crx, &id).unwrap_err().contains("isn't signed"));
        let mut changed = crx.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(signed_by(&changed, &id, &key).is_err());
        for cut in 0..crx.len() {
            assert!(signed_by(&crx[..cut], &id, &key).is_err());
        }
        let mut long = crx.clone();
        long[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(signed_by(&long, &id, &key).is_err());
    }

    #[test]
    fn reads_the_stores_answers() {
        assert!(newer("1.10", "1.9") && newer("2026.1223.54", "2026.1223.53.9") && !newer("1.0", "1") && !newer("1.2", "1.2.1"));
        let yes = r#"<gupdate protocol="2.0"><app appid="x" status="ok"><updatecheck _esb="true" codebase="https://x" status="ok" version="1.61.2"/></app></gupdate>"#;
        assert_eq!(offered(yes).as_deref(), Some("1.61.2"));
        assert_eq!(offered(r#"<app status="ok"><updatecheck status="noupdate"/></app>"#), None);
        assert_eq!(offered("<html>sorry</html>"), None);
        assert_eq!(offered(r#"<updatecheck status="ok" version="../x"/>"#), None);
    }

    /// With the real store: cargo test -- --ignored the_real_store
    #[test]
    #[ignore]
    fn the_real_store() {
        let id = "ddkjiahejlhfcafbddmgiahcphecmpfh";
        let mut crx = crate::extensions::download_crx(id).unwrap();
        assert!(opened(&crx, id).unwrap().starts_with(b"PK"));
        let last = crx.len() - 100;
        crx[last] ^= 1;
        assert!(opened(&crx, id).is_err());
        assert!(crate::extensions::newest(id, "1.0").unwrap().is_some());
        assert_eq!(crate::extensions::newest(id, "99999.0").unwrap(), None);
    }
}
