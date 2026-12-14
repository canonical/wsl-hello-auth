use crate::sta::block_on_sta;
use crate::FailureReason;
use std::sync::mpsc;
use std::time::Duration;
use windows::{
    core::{HSTRING, PCWSTR},
    Security::{
        Credentials::KeyCredentialManager,
        Cryptography::CryptographicBuffer,
    },
    UI::Popups::MessageDialog,
    Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow},
};

pub(crate) fn verify_user(key_name: &str, data_to_sign: &[u8]) -> Result<Vec<u8>, FailureReason> {
    if !block_on_sta(KeyCredentialManager::IsSupportedAsync()?)? {
        let _ = block_on_sta(
            MessageDialog::Create(&HSTRING::from("Windows Hello not supported"))?
                .ShowAsync()?,
        );

        return Err(FailureReason::WindowsHelloNotSupported);
    }

    let key = {
        let result = block_on_sta(KeyCredentialManager::OpenAsync(&HSTRING::from(key_name))?)?;
        FailureReason::from_credential_status(result.Status()?, key_name)?;
        result.Credential()?
    };

    let data = CryptographicBuffer::CreateFromByteArray(data_to_sign)?;

    let hello_focus = focus_hello_window();

    let result = block_on_sta(key.RequestSignAsync(&data)?)?;

    drop(hello_focus);

    FailureReason::from_credential_status(result.Status()?, key_name)?;

    let buffer = result.Result()?;
    let mut out = windows::core::Array::<u8>::with_len(buffer.Length()? as usize);
    CryptographicBuffer::CopyToByteArray(&buffer, &mut out)?;

    Ok(out.to_vec())
}

fn focus_hello_window() -> mpsc::SyncSender<()> {
    let (send_shutdown, wait_for_shutdown) = mpsc::sync_channel(0);

    std::thread::spawn(move || {
        let class_name = HSTRING::from("Credential Dialog Xaml Host");
        let hwnd = loop {
            match unsafe { FindWindowW(&class_name, PCWSTR::null()) } {
                Ok(hwnd) => break hwnd,
                Err(_) => match wait_for_shutdown.recv_timeout(Duration::from_millis(500)) {
                    Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) | Ok(()) => return,
                },
            }
        };

        let _ = unsafe { SetForegroundWindow(hwnd) };
    });

    send_shutdown
}
