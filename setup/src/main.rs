#![windows_subsystem = "windows"]
//! Unpacks nook.exe (build.rs packed it) into a temporary folder and lets it install itself: ../../src/setup.rs, which deletes the
//! folder too. What this is started with is passed on: /S installs without a window.
use std::{env, fs, io, process::{Command, exit}, time::{SystemTime, UNIX_EPOCH}};
use windows::{
    Win32::{
        Storage::Compression::{COMPRESS_ALGORITHM_LZMS, CreateDecompressor, Decompress, DECOMPRESSOR_HANDLE},
        UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
    },
    core::{HSTRING, w},
};

static PACKED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/nook.exe.z"));

fn main() {
    match run() {
        Ok(code) => exit(code),
        Err(e) => {
            // SAFETY: texts that outlive the call.
            unsafe { MessageBoxW(None, &HSTRING::from(format!("Nook can’t be installed: {e}")), w!("Nook"), MB_ICONERROR) };
            exit(1);
        }
    }
}

fn run() -> io::Result<i32> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_nanos());
    let folder = env::temp_dir().join(format!("nook-setup-{:x}{now:x}", std::process::id()));
    fs::create_dir(&folder)?; // fails rather than use one that's there
    let exe = folder.join("nook.exe");
    fs::write(&exe, unpack()?)?;
    let done = Command::new(&exe).arg("--setup").args(env::args_os().skip(1)).current_dir(env::temp_dir()).status()?;
    Ok(done.code().unwrap_or(1))
}

fn unpack() -> windows::core::Result<Vec<u8>> {
    let mut handle = DECOMPRESSOR_HANDLE::default();
    let mut size = 0;
    // SAFETY: Windows reads PACKED and writes at most the size it's given; the first call, with nowhere to write, only says how much.
    unsafe {
        CreateDecompressor(COMPRESS_ALGORITHM_LZMS, None, &mut handle)?;
        let _ = Decompress(handle, Some(PACKED.as_ptr().cast()), PACKED.len(), None, 0, Some(&mut size));
        let mut bytes = vec![0u8; size];
        Decompress(handle, Some(PACKED.as_ptr().cast()), PACKED.len(), Some(bytes.as_mut_ptr().cast()), size, None)?;
        Ok(bytes)
    }
}
