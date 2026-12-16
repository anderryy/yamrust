use windows::core::{Result, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0,
};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};

/// One auto-reset event per Windows session. A second launch can signal the
/// first even while its window and tray icon are still being created.
pub struct Instance(HANDLE);

impl Instance {
    pub fn claim(name: PCWSTR) -> Result<Option<Self>> {
        unsafe {
            let event = Self(CreateEventW(None, false, false, name)?);
            if GetLastError() == ERROR_ALREADY_EXISTS {
                SetEvent(event.0).ok()?;
                return Ok(None);
            }
            Ok(Some(event))
        }
    }

    pub fn take_restore_request(&self) -> bool {
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

#[test]
fn second_launch_signals_first_and_exit_allows_restart() {
    let name = windows::core::HSTRING::from(format!("Local\\YamRust.Test.{}", std::process::id()));
    let key = PCWSTR(name.as_ptr());
    let first = Instance::claim(key).unwrap().unwrap();
    assert!(!first.take_restore_request());
    assert!(Instance::claim(key).unwrap().is_none());
    assert!(first.take_restore_request());
    assert!(!first.take_restore_request());
    drop(first);
    assert!(Instance::claim(key).unwrap().is_some());
}
