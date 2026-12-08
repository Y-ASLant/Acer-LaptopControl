use std::{
    env, io,
    os::windows::{
        ffi::OsStrExt as _,
        io::{FromRawHandle as _, OwnedHandle},
    },
    ptr::null_mut,
};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, ERROR_CANCELLED, GetLastError, SetLastError},
        System::Threading::CreateMutexW,
        UI::{
            Shell::{
                IsUserAnAdmin, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW,
                ShellExecuteExW,
            },
            WindowsAndMessaging::{MB_ICONERROR, MessageBoxW, SW_SHOWNORMAL},
        },
    },
    core::w,
};

const ELEVATION_HANDOFF: &str = "--elevated-launch";

pub(super) fn prepare() -> io::Result<Option<OwnedHandle>> {
    if unsafe { IsUserAnAdmin() } == 0 {
        // The handoff does not grant access; it only prevents relaunching in a loop.
        if env::args_os()
            .nth(1)
            .is_some_and(|arg| arg == ELEVATION_HANDOFF)
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "需要管理员权限。",
            ));
        }
        request_elevation()?;
        return Ok(None);
    }
    // The firmware is shared across Windows sessions. Keep the mutex open until exit.
    // SAFETY: The wide literal is NUL-terminated and valid for the duration of the call.
    unsafe { claim_instance(w!("Global\\Y-ASLant.AcerLaptopControl")) }
}

fn request_elevation() -> io::Result<()> {
    let exe = env::current_exe()?;
    let path: Vec<_> = exe.as_os_str().encode_wide().chain([0]).collect();
    let params: Vec<_> = ELEVATION_HANDOFF.encode_utf16().chain([0]).collect();
    let mut launch = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("runas"),
        lpFile: path.as_ptr(),
        lpParameters: params.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    if unsafe { ShellExecuteExW(&mut launch) } == 0 {
        let error = io::Error::last_os_error();
        if error.raw_os_error() != Some(ERROR_CANCELLED as i32) {
            return Err(error);
        }
    }
    Ok(())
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
