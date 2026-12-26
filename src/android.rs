//! What ties the game to its Android app (android/java/MainActivity.java).

use std::sync::atomic::{AtomicBool, Ordering};

static CAN_GO_BACK: AtomicBool = AtomicBool::new(false);

/// Tell the app, once per frame, whether the Back button has something to close.
pub fn set_can_go_back(yes: bool) {
    CAN_GO_BACK.store(yes, Ordering::Relaxed);
}

/// Called by miniquad when the app starts.
#[no_mangle]
extern "C" fn quad_main() {
    crate::main();
}

/// `MainActivity.setDensity()`: how many pixels make one of Android's units.
#[no_mangle]
extern "C" fn Java_io_github_mobereal_capsize_MainActivity_setDensity(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    density: f32,
) {
    crate::board::set_density(density);
}

/// `MainActivity.canGoBack()`: whether the game wants the Back button for itself.
#[no_mangle]
extern "C" fn Java_io_github_mobereal_capsize_MainActivity_canGoBack(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
) -> u8 {
    CAN_GO_BACK.load(Ordering::Relaxed) as u8
}

// ----- Updating (src/updates.rs), which the app does through Android -------

use crate::updates::{tell, News};
use macroquad::miniquad::native::android::{attach_jni_env, ndk_sys, ndk_utils, ACTIVITY};

/// How the names of the releases' files for this system end.
pub const FILE_END: Option<&str> = Some("android.apk");

/// Look at the latest release, in the background.
pub fn look(url: &str) {
    ask_app("checkForUpdate", url, None);
}

/// Download a new version, and have Android ask the player to install it.
pub fn install(url: String, size: u64) {
    ask_app("installUpdate", &url, Some(size));
}

/// Show a page in the browser.
pub fn open_page(url: &str) {
    ask_app("openPage", url, None);
}

/// Never needed: Android closes the app to update it.
pub fn restart() -> bool {
    false
}

/// Call one of MainActivity's methods, from the thread that draws the game.
fn ask_app(method: &str, url: &str, size: Option<u64>) {
    let Ok(url) = std::ffi::CString::new(url) else { return };
    // SAFETY: the methods exist in MainActivity with these parameters, and don't throw. This
    // thread stays attached to Java for as long as the app runs.
    unsafe {
        let env = attach_jni_env();
        let url = (**env).NewStringUTF.unwrap()(env, url.as_ptr());
        match size {
            None => ndk_utils::call_void_method!(env, ACTIVITY, method, "(Ljava/lang/String;)V", url),
            Some(size) => {
                ndk_utils::call_void_method!(env, ACTIVITY, method, "(Ljava/lang/String;J)V", url, size as i64)
            }
        }
        (**env).DeleteLocalRef.unwrap()(env, url);
    }
}

/// `MainActivity.updateChecked()`: what latest.txt says, or null if it can't be read.
#[no_mangle]
unsafe extern "C" fn Java_io_github_mobereal_capsize_MainActivity_updateChecked(
    env: *mut ndk_sys::JNIEnv,
    _class: *mut std::ffi::c_void,
    answer: ndk_sys::jbyteArray,
) {
    let text = (!answer.is_null()).then(|| {
        let len = (**env).GetArrayLength.unwrap()(env, answer);
        let mut bytes = vec![0u8; len as usize];
        (**env).GetByteArrayRegion.unwrap()(env, answer, 0, len, bytes.as_mut_ptr() as *mut _);
        String::from_utf8_lossy(&bytes).into_owned()
    });
    tell(News::Latest(text));
}

/// `MainActivity.updateProgress()`: how much of the download is in, from 0 to 1.
#[no_mangle]
extern "C" fn Java_io_github_mobereal_capsize_MainActivity_updateProgress(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    part: f32,
) {
    tell(News::Progress(part));
}

/// `MainActivity.updateStatus()`: the numbers are the ones there.
#[no_mangle]
extern "C" fn Java_io_github_mobereal_capsize_MainActivity_updateStatus(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
    status: i32,
) {
    tell(match status {
        0 => News::Installing,
        1 => News::Cancelled,
        2 => News::Failed("The download didn't work. Please try again.".into()),
        _ => News::Failed("Android couldn't install the update. You can download it yourself instead.".into()),
    });
}
