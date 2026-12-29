//! Shared open and error path for the device examples.

use std::process::ExitCode;

use highdock_rs::{Device, UsbTransport};

pub async fn open() -> highdock_rs::Result<Device<UsbTransport>> {
    Device::open_first().await
}

pub fn finish<E: std::fmt::Display>(result: Result<(), E>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}
