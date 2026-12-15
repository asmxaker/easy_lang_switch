//! System keyboard layout: reading the active input source and switching it.

use std::ffi::c_void;
use std::ptr::NonNull;

use anyhow::{anyhow, bail, Result};
use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType};

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn TISCopyCurrentKeyboardInputSource() -> *const CFType;
    fn TISGetInputSourceProperty(source: *const CFType, key: *const CFString) -> *const CFType;
    fn TISCreateInputSourceList(
        properties: *const CFType,
        include_all_installed: u8,
    ) -> *const CFArray<CFType>;
    fn TISSelectInputSource(source: *const CFType) -> i32;
    static kTISPropertyInputSourceID: *const CFString;
}

#[repr(C)]
struct DispatchQueue {
    _private: [u8; 0],
}

type DispatchWork = unsafe extern "C" fn(*mut c_void);

extern "C" {
    #[link_name = "_dispatch_main_q"]
    static dispatch_main_q: DispatchQueue;
    fn dispatch_sync_f(queue: *const DispatchQueue, context: *mut c_void, work: DispatchWork);
    fn pthread_main_np() -> i32;
}

struct MainJob<F, T> {
    f: F,
    result: *mut Option<T>,
}

unsafe extern "C" fn run_main_job<F: FnOnce() -> T, T>(context: *mut c_void) {
    let MainJob { f, result } = *unsafe { Box::from_raw(context.cast::<MainJob<F, T>>()) };
    let value = f();
    unsafe { *result = Some(value) };
}

/// Runs `f` on the main thread and returns its result.
///
/// HIToolbox (TIS) asserts that it is used on the main queue, while conversion
/// runs on a worker thread. The main thread must therefore be pumping its run
/// loop whenever this is called from another thread.
fn on_main_thread<F: FnOnce() -> T, T>(f: F) -> T {
    if unsafe { pthread_main_np() } != 0 {
        return f();
    }
    let mut result = None;
    let job = Box::new(MainJob {
        f,
        result: &mut result,
    });
    let context = Box::into_raw(job).cast::<c_void>();
    unsafe {
        dispatch_sync_f(&dispatch_main_q, context, run_main_job::<F, T>);
    }
    result.expect("the main-thread layout job did not run")
}

fn property_string(source: *const CFType, key: *const CFString) -> Option<String> {
    unsafe {
        let value = TISGetInputSourceProperty(source, key);
        if value.is_null() {
            return None;
        }
        Some((&*(value as *const CFString)).to_string())
    }
}

/// Maps an Apple input source id to our layout id.
pub fn map_source_id(id: &str) -> Option<&'static str> {
    if id.contains("RussianWin") {
        Some("ru")
    } else if id.contains("Russian") {
        Some("ru-mac")
    } else if id.ends_with(".US") || id.ends_with(".ABC") || id.contains("USInternational") {
        Some("en")
    } else {
        None
    }
}

pub fn current_layout() -> Option<String> {
    on_main_thread(|| unsafe {
        let raw = TISCopyCurrentKeyboardInputSource();
        if raw.is_null() {
            return None;
        }
        let source = CFRetained::from_raw(NonNull::new(raw as *mut CFType)?);
        let id = property_string(&*source, kTISPropertyInputSourceID)?;
        map_source_id(&id).map(str::to_string)
    })
}

pub fn select_layout(target: &str) -> Result<()> {
    on_main_thread(|| unsafe {
        let raw = TISCreateInputSourceList(std::ptr::null(), 0);
        let list = NonNull::new(raw as *mut CFArray<CFType>)
            .ok_or_else(|| anyhow!("no keyboard input sources available"))?;
        let list: CFRetained<CFArray<CFType>> = CFRetained::from_raw(list);
        for source in list.iter() {
            let Some(id) = property_string(&*source, kTISPropertyInputSourceID) else {
                continue;
            };
            let matches = map_source_id(&id).is_some_and(|mapped| mapped == target);
            if matches && TISSelectInputSource(&*source) == 0 {
                return Ok(());
            }
        }
        bail!("no enabled input source for layout `{target}`")
    })
}

#[cfg(test)]
mod tests {
    use super::map_source_id;

    #[test]
    fn maps_apple_input_sources() {
        assert_eq!(map_source_id("com.apple.keylayout.US"), Some("en"));
        assert_eq!(map_source_id("com.apple.keylayout.ABC"), Some("en"));
        assert_eq!(map_source_id("com.apple.keylayout.Russian"), Some("ru-mac"));
        assert_eq!(map_source_id("com.apple.keylayout.RussianWin"), Some("ru"));
        assert_eq!(map_source_id("com.apple.keylayout.German"), None);
    }
}
