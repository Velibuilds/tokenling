//! What only Windows can do: what's playing, which screen has the moon, and staying just above the wallpaper.
use serde_json::{json, Value};

/// Shrinks a cover to 17 x 17 big pixels.
pub fn pixel_art(bytes: &[u8]) -> Option<String> {
    use base64::Engine; let i = image::load_from_memory(bytes).ok()?; let n = i.width().min(i.height());
    let s = i.crop_imm((i.width() - n) / 2, (i.height() - n) / 2, n, n).resize_exact(17, 17, image::imageops::FilterType::Triangle); let mut out = std::io::Cursor::new(vec![]);
    s.write_to(&mut out, image::ImageFormat::Png).ok()?; Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(out.into_inner())))
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::{sync::mpsc::Receiver, time::Duration};
    use windows::{core::{Interface, PCWSTR}, Media::Control::*, Storage::Streams::*, Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*}};

    fn cover(p: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> windows::core::Result<Vec<u8>> {
        let s = p.Thumbnail()?.OpenReadAsync()?.get()?; let n = s.Size()?; if n == 0 || n > 16 << 20 { return Ok(vec![]); }
        let input: IInputStream = s.cast()?; let r = DataReader::CreateDataReader(&input)?; r.LoadAsync(n as u32)?.get()?; let mut b = vec![0u8; r.UnconsumedBufferLength()? as usize]; r.ReadBytes(&mut b)?; Ok(b)
    }
    fn read(s: &GlobalSystemMediaTransportControlsSession) -> windows::core::Result<(Value, GlobalSystemMediaTransportControlsSessionMediaProperties)> {
        let p = s.TryGetMediaPropertiesAsync()?.get()?; let mut artist = p.Artist()?.to_string(); if artist.is_empty() { artist = p.AlbumArtist()?.to_string(); }
        let playing = s.GetPlaybackInfo()?.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing; let t = s.GetTimelineProperties()?;
        let (start, end, mut pos, upd) = (t.StartTime()?.Duration, t.EndTime()?.Duration, t.Position()?.Duration, t.LastUpdatedTime()?.UniversalTime);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as i64 / 100 + 116_444_736_000_000_000; if playing && upd > 0 && now > upd { pos += now - upd; }
        let (dur, pos) = ((end - start) as f64 / 1e7, (pos - start) as f64 / 1e7);
        Ok((json!({ "has": true, "playing": playing, "title": p.Title()?.to_string(), "artist": artist, "pos": pos.clamp(0.0, dur.max(0.0)), "dur": dur }), p))
    }
    pub fn media(cmds: Receiver<String>, show: impl Fn(Value)) {
        let Ok(m) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|o| o.get()) else { return }; let (mut key, mut art, mut tries) = (String::new(), String::new(), 0);
        loop {
            let mut v = json!({ "has": false });
            if let Ok(s) = m.GetCurrentSession() { if let Ok((o, p)) = read(&s) { v = o; let k = format!("{}|{}", v["title"], v["artist"]); if k != key { key = k; art.clear(); tries = 0; } if art.is_empty() && tries < 5 { tries += 1; art = cover(&p).ok().and_then(|b| pixel_art(&b)).unwrap_or_default(); } v["art"] = json!(art); } }
            show(v);
            if let Ok(c) = cmds.recv_timeout(Duration::from_secs(1)) { if let Ok(s) = m.GetCurrentSession() { let _ = match c.as_str() { "play" => s.TryTogglePlayPauseAsync(), "next" => s.TrySkipNextAsync(), _ => s.TrySkipPreviousAsync() }.and_then(|o| o.get()); } std::thread::sleep(Duration::from_millis(150)); }
        }
    }

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    fn narrow(b: &[u16]) -> String { String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]) }
    unsafe fn class(h: HWND) -> String { let mut b = [0u16; 64]; let n = GetClassNameW(h, &mut b); String::from_utf16_lossy(&b[..n.max(0) as usize]) }
    unsafe fn step(h: HWND, c: GET_WINDOW_CMD) -> Option<HWND> { GetWindow(h, c).ok().filter(|x| !x.is_invalid()) }
    /// Same rule as PixelWidgets: right above the desktop, below every normal window.
    pub fn settle(list: &[isize]) {
        unsafe {
            let name = wide("Progman"); let desk = FindWindowW(PCWSTR(name.as_ptr()), PCWSTR::null()).ok().filter(|h| !h.is_invalid()); let ours = |h: HWND| list.contains(&(h.0 as isize));
            for v in list {
                let h = HWND(*v as *mut _); if !IsWindowVisible(h).as_bool() { continue; } let (mut good, mut n) = (false, step(h, GW_HWNDNEXT));
                while let Some(x) = n { if ours(x) || !IsWindowVisible(x).as_bool() { n = step(x, GW_HWNDNEXT); continue; } let c = class(x); good = c == "Progman" || c == "WorkerW"; break; }
                if desk.is_some() && good { continue; } let mut after = HWND_BOTTOM;
                if let Some(d) = desk { let mut a = step(d, GW_HWNDPREV); while let Some(x) = a { if ours(x) || class(x) == "WorkerW" { a = step(x, GW_HWNDPREV); } else { break; } } after = a.unwrap_or(HWND_TOP); }
                let _ = SetWindowPos(h, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }
    /// The device name of the screen whose WinRust wallpaper is the moon.
    pub fn moon() -> Option<String> {
        let f = std::path::Path::new(&std::env::var_os("APPDATA")?).join("WinRust").join("wallpaper.txt"); let s = std::fs::read_to_string(f).ok()?;
        let id = s.lines().filter_map(|l| l.trim().strip_prefix("monitor=")?.split_once('\t')).find(|(_, v)| crate::projects::base(v).to_lowercase().contains("moon"))?.0.to_string();
        unsafe {
            for i in 0.. {
                let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() }; if !EnumDisplayDevicesW(PCWSTR::null(), i, &mut d, 0).as_bool() { return None; }
                let mut m = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
                if EnumDisplayDevicesW(PCWSTR(d.DeviceName.as_ptr()), 0, &mut m, 1).as_bool() && narrow(&m.DeviceID).eq_ignore_ascii_case(&id) { return Some(narrow(&d.DeviceName)); }
            }
        }
        None
    }
}
#[cfg(not(windows))]
mod imp {
    use super::*;
    pub fn media(cmds: std::sync::mpsc::Receiver<String>, show: impl Fn(Value)) { let mut p = std::env::var_os("TOKENLING_FAKE").is_some(); if !p { return; } loop { show(json!({ "has": true, "playing": p, "title": "Example song", "artist": "Example artist", "pos": 80, "dur": 200 })); if cmds.recv().is_err() { return; } p = !p; } }
    pub fn settle(_: &[isize]) {}
    pub fn moon() -> Option<String> { None }
}
pub use imp::*;
