//! Updating on Windows (src/updates.rs): the internet through Windows' own WinHTTP, and
//! putting a new version in the place of the running one.

use crate::updates::{tell, News, VERSION};
use std::ffi::c_void;
use std::io;
use std::path::Path;
use std::ptr::{null, null_mut};

/// How the names of the releases' files for this system end.
pub const FILE_END: Option<&str> = Some("windows-x64.exe");

/// Look at the latest release, in the background.
pub fn look(url: &'static str) {
    std::thread::spawn(move || {
        let answer = fetch(url, |_| {}).ok().and_then(|bytes| String::from_utf8(bytes).ok());
        tell(News::Latest(answer));
        // After an update, the version before it is left behind. (It was still closing when
        // this one started.)
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::fs::remove_file(exe.with_extension("old"));
        }
    });
}

/// Download a new version and put it in the place of this one, in the background.
pub fn install(url: String, size: u64) {
    std::thread::spawn(move || {
        let progress = |bytes: usize| tell(News::Progress((bytes as f32 / size.max(1) as f32).min(1.0)));
        let program = match fetch(&url, progress) {
            Ok(bytes) if bytes.len() as u64 == size && bytes.starts_with(b"MZ") => bytes,
            _ => return tell(News::Failed("The download didn't work. Please try again.".into())),
        };
        match std::env::current_exe().and_then(|exe| replace(&exe, &program)) {
            Ok(()) => tell(News::Ready),
            Err(_) => tell(News::Failed(
                "The new version can't be saved in the game's folder. You can download it yourself instead.".into(),
            )),
        }
    });
}

/// Put a new program in the place of one that may be running. Windows doesn't let that be
/// overwritten, but it can be renamed. The name stays, so that shortcuts keep working.
fn replace(exe: &Path, program: &[u8]) -> io::Result<()> {
    let (new, old) = (exe.with_extension("new"), exe.with_extension("old"));
    let written = std::fs::write(&new, program).and_then(|()| {
        let _ = std::fs::remove_file(&old);
        std::fs::rename(exe, &old)
    });
    if let Err(e) = written {
        let _ = std::fs::remove_file(&new);
        return Err(e);
    }
    std::fs::rename(&new, exe).inspect_err(|_| {
        let _ = std::fs::rename(&old, exe);
        let _ = std::fs::remove_file(&new);
    })
}

/// Start the program that is now in this one's place.
pub fn restart() -> bool {
    std::env::current_exe().and_then(|exe| std::process::Command::new(exe).spawn()).is_ok()
}

/// Show a page in the browser.
pub fn open_page(url: &str) {
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            window: *mut c_void,
            verb: *const u16,
            file: *const u16,
            parameters: *const u16,
            folder: *const u16,
            show: i32,
        ) -> *mut c_void;
    }
    const SW_SHOWNORMAL: i32 = 1;
    // SAFETY: the texts end with a zero and outlive the call.
    unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(url).as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> *mut c_void;
    fn WinHttpConnect(session: *mut c_void, host: *const u16, port: u16, reserved: u32) -> *mut c_void;
    fn WinHttpOpenRequest(
        connection: *mut c_void,
        verb: *const u16,
        path: *const u16,
        version: *const u16,
        referrer: *const u16,
        accept: *const *const u16,
        flags: u32,
    ) -> *mut c_void;
    fn WinHttpSendRequest(
        request: *mut c_void,
        headers: *const u16,
        headers_len: u32,
        body: *const c_void,
        body_len: u32,
        total_len: u32,
        context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(request: *mut c_void, reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        request: *mut c_void,
        what: u32,
        name: *const u16,
        out: *mut c_void,
        out_len: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpReadData(request: *mut c_void, out: *mut c_void, room: u32, read: *mut u32) -> i32;
    fn WinHttpCloseHandle(handle: *mut c_void) -> i32;
}

/// One of WinHTTP's handles, closed when it's no longer needed.
struct Handle(*mut c_void);

impl Handle {
    fn new(handle: *mut c_void) -> io::Result<Handle> {
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Handle(handle))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle is open, and isn't used after this.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Get what is at an https address. WinHTTP follows redirects, and checks that the server is
/// who it says it is. `progress` hears how many bytes are in.
fn fetch(url: &str, progress: impl Fn(usize)) -> io::Result<Vec<u8>> {
    const AUTOMATIC_PROXY: u32 = 4;
    const SECURE: u32 = 0x0080_0000;
    const STATUS_AS_NUMBER: u32 = 19 | 0x2000_0000;
    const HTTPS: u16 = 443;

    let address = url.strip_prefix("https://").ok_or(io::ErrorKind::InvalidInput)?;
    let (host, path) = address.split_once('/').ok_or(io::ErrorKind::InvalidInput)?;
    let agent = wide(&format!("MoBe-Capsize/{VERSION}")); // GitHub wants a name
    let (host, path) = (wide(host), wide(&format!("/{path}")));

    // SAFETY: the texts end with a zero and outlive the calls; the handles are open; and the
    // sizes given are those of the buffers.
    unsafe {
        let session = Handle::new(WinHttpOpen(agent.as_ptr(), AUTOMATIC_PROXY, null(), null(), 0))?;
        let connection = Handle::new(WinHttpConnect(session.0, host.as_ptr(), HTTPS, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            wide("GET").as_ptr(),
            path.as_ptr(),
            null(),
            null(),
            null(),
            SECURE,
        ))?;
        check(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
        check(WinHttpReceiveResponse(request.0, null_mut()))?;
        let (mut status, mut len) = (0u32, 4u32);
        let out = &mut status as *mut u32 as *mut c_void;
        check(WinHttpQueryHeaders(request.0, STATUS_AS_NUMBER, null(), out, &mut len, null_mut()))?;
        if status != 200 {
            return Err(io::Error::other(format!("status {status}")));
        }
        let mut bytes = Vec::new();
        let mut part = vec![0u8; 64 * 1024];
        loop {
            let mut read = 0;
            check(WinHttpReadData(request.0, part.as_mut_ptr() as *mut c_void, part.len() as u32, &mut read))?;
            if read == 0 {
                return Ok(bytes);
            }
            bytes.extend_from_slice(&part[..read as usize]);
            progress(bytes.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the internet, so it only runs when asked for, as GitHub's build does.
    #[test]
    #[ignore]
    fn downloads_a_release() {
        let url =
            "https://github.com/MoBeReal/mobe-capsize/releases/download/v0.6.0/MoBeCapsize-v0.6.0-windows-x64.exe";
        let program = fetch(url, |_| {}).unwrap();
        assert_eq!(program.len(), 2_860_544);
        assert!(program.starts_with(b"MZ"));
        assert!(fetch(&url.replace("v0.6.0", "v0.0.0"), |_| {}).is_err(), "there is no such release");
    }

    /// Uses a copy of the command prompt as the running program.
    #[test]
    fn replaces_a_running_program() {
        let dir = std::env::temp_dir().join(format!("capsize-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("game v0.6.0.exe");
        std::fs::copy(std::env::var_os("ComSpec").unwrap(), &exe).unwrap();
        let mut running = std::process::Command::new(&exe).stdin(std::process::Stdio::piped()).spawn().unwrap();
        // Windows can keep the file to itself for a moment while the program starts (error 32).
        let started = std::time::Instant::now();
        for text in [b"one", b"two"] {
            while let Err(e) = replace(&exe, text) {
                assert!(e.raw_os_error() == Some(32) && started.elapsed().as_secs() < 5, "{e}");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert_eq!(std::fs::read(&exe).unwrap(), text);
            assert!(!exe.with_extension("new").exists());
            if text == b"one" {
                assert!(exe.with_extension("old").exists());
                running.kill().unwrap();
                running.wait().unwrap();
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
