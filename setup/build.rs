#[path = "version.rs"]
mod version;

use windows::Win32::Storage::Compression::{COMPRESS_ALGORITHM_LZMS, COMPRESSOR_HANDLE, Compress, CreateCompressor};

fn main() {
    let nook = std::env::var("NOOK_EXE").expect("NOOK_EXE: the nook.exe to install");
    for path in [&nook, "../Cargo.toml", "version.rs", "setup.rc", "setup.manifest"] {
        println!("cargo:rerun-if-changed={path}");
    }
    println!("cargo:rerun-if-env-changed=NOOK_EXE");
    // Its libraries come from System32 only, not from the folder it was downloaded to.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    let toml = std::fs::read_to_string("../Cargo.toml").expect("Nook's Cargo.toml");
    let version = toml.lines().find_map(|l| l.strip_prefix("version = \"")?.strip_suffix('"')).expect("its version");
    version::describe("setup.rc", "Nook Setup", "nook-setup.exe", version);

    // Windows' own LZMS: nothing to add for unpacking it.
    let bytes = std::fs::read(&nook).expect("could not read NOOK_EXE");
    let (mut handle, mut packed, mut size) = (COMPRESSOR_HANDLE::default(), vec![0u8; bytes.len() * 2], 0);
    // SAFETY: Windows reads `bytes` and writes at most the size of `packed`.
    unsafe {
        CreateCompressor(COMPRESS_ALGORITHM_LZMS, None, &mut handle).expect("Windows 8 or later");
        Compress(handle, Some(bytes.as_ptr().cast()), bytes.len(), Some(packed.as_mut_ptr().cast()), packed.len(), &mut size).expect("could not pack Nook");
    }
    let out = std::path::Path::new(&std::env::var("OUT_DIR").expect("cargo sets it")).join("nook.exe.z");
    std::fs::write(out, &packed[..size]).expect("OUT_DIR is writable");
}
