use std::{
    io,
    os::windows::io::{FromRawHandle as _, OwnedHandle},
    ptr::null_mut,
};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError, SetLastError},
        System::Threading::CreateMutexW,
        UI::{
            Shell::IsUserAnAdmin,
            WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
        },
    },
    core::w,
};

pub(super) fn prepare() -> io::Result<Option<OwnedHandle>> {
    // The manifest handles elevation before startup. Reject any unelevated process.
    if unsafe { IsUserAnAdmin() } == 0 {
        return Ok(None);
    }
    // The firmware is shared across Windows sessions. Keep the mutex open until exit.
    // SAFETY: The wide literal is NUL-terminated and valid for the duration of the call.
    unsafe { claim_instance(w!("Global\\Y-ASLant.AcerLaptopControl")) }
}

/// # Safety
/// `name` must point to a live, NUL-terminated UTF-16 string.
unsafe fn claim_instance(name: *const u16) -> io::Result<Option<OwnedHandle>> {
    // SAFETY: `name` satisfies the contract above; null selects default security attributes.
    let (handle, error) = unsafe {
        SetLastError(0);
        (CreateMutexW(std::ptr::null(), 0, name), GetLastError())
    };
    if handle.is_null() {
        return Err(io::Error::from_raw_os_error(error as i32));
    }
    // SAFETY: A successful CreateMutexW returns a non-null handle that the caller owns.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    Ok((error != ERROR_ALREADY_EXISTS).then_some(handle))
}

pub(super) fn show_error(error: &io::Error) {
    let text: Vec<_> = error.to_string().encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            w!("AcerControl 无法启动"),
            MB_ICONERROR,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::claim_instance;

    #[test]
    fn second_instance_is_denied_until_first_exits() {
        let name: Vec<_> = format!("Local\\AcerLaptopControl.test.{}", std::process::id())
            .encode_utf16()
            .chain([0])
            .collect();
        let first = unsafe { claim_instance(name.as_ptr()) }.unwrap().unwrap();
        assert!(unsafe { claim_instance(name.as_ptr()) }.unwrap().is_none());
        drop(first);
        assert!(unsafe { claim_instance(name.as_ptr()) }.unwrap().is_some());
    }
}
