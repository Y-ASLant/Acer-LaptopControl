use cpui::{
    Ui,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
};
use std::{
    io,
    os::windows::io::{FromRawHandle as _, OwnedHandle},
    ptr::null_mut,
};
use windows_sys::{
    Win32::{
        Foundation::{
            ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, SetLastError, WPARAM,
        },
        Graphics::Dwm::{
            DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmExtendFrameIntoClientArea,
            DwmSetWindowAttribute,
        },
        System::Threading::CreateMutexW,
        UI::{
            Controls::MARGINS,
            Shell::{DefSubclassProc, IsUserAnAdmin, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                GWL_STYLE, GetWindowLongW, ICON_BIG, LoadIconW, MB_ICONERROR, MessageBoxW,
                STYLESTRUCT, SendMessageW, SetWindowLongW, WM_NCDESTROY, WM_SETICON,
                WM_STYLECHANGING, WS_MAXIMIZEBOX,
            },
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

// winit rewrites the window style when showing the window. Keep Snap and maximize disabled.
unsafe extern "system" fn fixed_window(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: Windows passes a writable STYLESTRUCT for WM_STYLECHANGING.
    unsafe {
        match message {
            WM_STYLECHANGING if wparam as i32 == GWL_STYLE => {
                (*(lparam as *mut STYLESTRUCT)).styleNew &= !WS_MAXIMIZEBOX;
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(hwnd, Some(fixed_window), id);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}

pub(super) fn configure_window(ui: &Ui<'_>) {
    let Ok(handle) = ui.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(window) = handle.as_raw() else {
        return;
    };
    let hwnd = window.hwnd.get() as HWND;
    // SAFETY: The UI thread owns this HWND. The subclass stores no borrowed state.
    unsafe {
        SetWindowSubclass(hwnd, Some(fixed_window), 0, 0);
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        SetWindowLongW(hwnd, GWL_STYLE, (style & !WS_MAXIMIZEBOX) as i32);

        // A one-pixel DWM frame gives a fixed-size window a native shadow without a sizing border.
        let margins = MARGINS {
            cyBottomHeight: 1,
            ..Default::default()
        };
        DwmExtendFrameIntoClientArea(hwnd, &margins);
        let corner = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const corner).cast(),
            size_of_val(&corner) as u32,
        );

        if let Some(module) = window.hinstance {
            let icon = LoadIconW(module.get() as _, std::ptr::without_provenance(1));
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as _, icon as _);
        }
    }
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
