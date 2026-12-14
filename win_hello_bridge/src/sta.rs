//! Minimal STA plumbing: initialize COM/WinRT and block on WinRT futures while
//! pumping messages. Windows Hello's UI only progresses on a pumped STA, so a
//! plain wait on the async operation would deadlock the dialog.

use std::future::{Future, IntoFuture};
use std::task::{Context, Poll, Waker};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_SINGLETHREADED};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MsgWaitForMultipleObjectsEx, PeekMessageW, TranslateMessage, MSG,
    MSG_WAIT_FOR_MULTIPLE_OBJECTS_EX_FLAGS, PM_REMOVE, QS_ALLINPUT,
};

pub fn init_sta() -> windows::core::Result<()> {
    // RoInitialize(RO_INIT_SINGLETHREADED): COM STA plus WinRT, like C++/WinRT init_apartment.
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }
}

/// Poll `fut` to completion on this STA while pumping messages, since WinRT
/// async operations on an STA require a pumped message loop to progress.
pub fn block_on_sta<T, F: IntoFuture<Output = T>>(fut: F) -> T {
    let mut fut = Box::pin(fut.into_future());
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
        pump_once();
    }
}

fn pump_once() {
    unsafe {
        let mut msg = MSG::default();
        if PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        } else {
            MsgWaitForMultipleObjectsEx(
                None,
                100,
                QS_ALLINPUT,
                MSG_WAIT_FOR_MULTIPLE_OBJECTS_EX_FLAGS(0),
            );
        }
    }
}
