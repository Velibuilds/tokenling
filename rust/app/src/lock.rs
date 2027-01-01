//! Keeps a small secret unreadable for other people on this computer: with your Windows login, or with a key in the Mac's keychain.
use engine::sys::Res;

#[cfg(windows)]
fn turn(b: &[u8], hide: bool) -> Res<Vec<u8>> {
    use windows::Win32::{Foundation::{LocalFree, HLOCAL}, Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB}};
    let (i, mut o) = (CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 }, CRYPT_INTEGER_BLOB::default());
    // Safe: Windows only reads `i`, and `o` is its own memory, copied and then given back.
    unsafe { if hide { CryptProtectData(&i, windows::core::PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o) } else { CryptUnprotectData(&i, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut o) }.map_err(|e| e.message())?; let out = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec(); let _ = LocalFree(Some(HLOCAL(o.pbData as *mut _))); Ok(out) }
}
#[cfg(target_os = "macos")]
fn turn(b: &[u8], hide: bool) -> Res<Vec<u8>> {
    use ring::{aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305, NONCE_LEN}, rand::{SecureRandom, SystemRandom}}; use security_framework::passwords::{get_generic_password, set_generic_password}; const WHO: (&str, &str) = ("Tokenling Safe Storage", "Tokenling");
    let no = |_| "The keychain can’t be used".to_string(); let rand = SystemRandom::new();
    let key = match get_generic_password(WHO.0, WHO.1) { Ok(k) => k, Err(e) if hide && e.code() == -25300 => { let mut k = [0u8; 32]; rand.fill(&mut k).map_err(no)?; set_generic_password(WHO.0, WHO.1, &k).map_err(|e| e.to_string())?; k.to_vec() } Err(e) => return Err(e.to_string()) }; let key = LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &key).map_err(no)?);
    if hide { let mut n = [0u8; NONCE_LEN]; rand.fill(&mut n).map_err(no)?; let mut v = b.to_vec(); key.seal_in_place_append_tag(Nonce::assume_unique_for_key(n), Aad::empty(), &mut v).map_err(no)?; Ok([&n[..], &v].concat()) }
    else { if b.len() < NONCE_LEN { return Err("Too short".into()); } let (n, v) = b.split_at(NONCE_LEN); let mut v = v.to_vec(); let n = Nonce::try_assume_unique_for_key(n).map_err(no)?; let l = key.open_in_place(n, Aad::empty(), &mut v).map_err(no)?.len(); v.truncate(l); Ok(v) }
}
#[cfg(not(any(windows, target_os = "macos")))]
fn turn(_: &[u8], _: bool) -> Res<Vec<u8>> { Err("Only on Windows and Mac".into()) }

pub fn hide(b: &[u8]) -> Res<Vec<u8>> { turn(b, true) }
pub fn show(b: &[u8]) -> Res<Vec<u8>> { turn(b, false) }

#[cfg(all(test, windows))]
mod tests { #[test] fn hidden_and_back() { let s = "postgres://sara:pässword@server/team".as_bytes(); let h = super::hide(s).unwrap(); assert!(!h.windows(8).any(|w| w == &s[11..19])); assert_eq!(super::show(&h).unwrap(), s); let mut bad = h.clone(); let m = bad.len() / 2; bad[m] ^= 1; assert!(super::show(&bad).is_err()); assert!(super::show(b"plain").is_err()); } }
