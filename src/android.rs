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
