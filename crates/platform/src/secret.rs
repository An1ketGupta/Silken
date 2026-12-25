//! Encryption that only this Windows account on this PC can undo.
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::*;
use windows::core::*;

fn take(b: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        let v = if b.pbData.is_null() { vec![] } else { std::slice::from_raw_parts(b.pbData, b.cbData as usize).to_vec() };
        let _ = LocalFree(Some(HLOCAL(b.pbData as _)));
        v
    }
}
fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB { CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as _ } }

pub fn lock(plain: &[u8]) -> Result<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptProtectData(&blob(plain), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)? }
    Ok(take(out))
}
pub fn unlock(locked: &[u8]) -> Result<Vec<u8>> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    unsafe { CryptUnprotectData(&blob(locked), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)? }
    Ok(take(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_undamaged_data_comes_back() {
        let mut l = lock(b"a licence").unwrap();
        assert!(!l.windows(7).any(|w| w == b"licence"));
        assert_eq!(unlock(&l).unwrap(), b"a licence");
        let middle = l.len() / 2;
        l[middle] ^= 1;
        assert!(unlock(&l).is_err() && unlock(b"").is_err());
    }
}
