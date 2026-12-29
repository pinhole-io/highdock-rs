//! Copy one recording to a local file.
//!
//! Arguments: recording name, output path.

#[path = "common/mod.rs"]
mod common;

use std::fs;
use std::path::PathBuf;

#[tokio::main]
async fn main() -> std::process::ExitCode {
    common::finish(run().await)
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let Some(name) = args.next() else {
        return Err("usage: download <recording-name> <output-path>".into());
    };
    let Some(path) = args.next() else {
        return Err("usage: download <recording-name> <output-path>".into());
    };
    let path = PathBuf::from(path);

    let mut device = common::open().await?;
    let recordings = device.list_recordings().await?;
    let Some(recording) = recordings.into_iter().find(|item| item.name == name) else {
        return Err("recording is not on the card".into());
    };
    let expected = recording.bytes;
    let mut bytes = Vec::with_capacity(expected as usize);
    device
        .download(&recording, |chunk| {
            bytes.extend_from_slice(chunk);
            Ok(())
        })
        .await?;
    fs::write(&path, &bytes)?;
    println!(
        "{} {} bytes -> {}",
        recording.name,
        bytes.len(),
        path.display()
    );
    if bytes.len() as u32 != expected {
        return Err(format!(
            "local file is {} bytes and the catalog says {expected}",
            bytes.len()
        )
        .into());
    }
    Ok(())
}
