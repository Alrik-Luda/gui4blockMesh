//! Content fingerprints, used to notice that the dictionary was edited outside the GUI.
//!
//! This is accident detection, not security: two 64-bit FNV-1a hashes and the length.

use std::path::Path;

use crate::StoreError;

const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const FNV_OFFSET_A: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_OFFSET_B: u64 = 0x8422_2325_cbf2_9ce4;

/// FNV-1a over `bytes` starting from `offset`.
fn fnv1a(bytes: &[u8], offset: u64) -> u64 {
    bytes.iter().fold(offset, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
    })
}

/// The fingerprint of some bytes as a fixed-length lowercase hex string.
pub fn fingerprint_bytes(bytes: &[u8]) -> String {
    format!(
        "{:016x}{:016x}{:08x}",
        fnv1a(bytes, FNV_OFFSET_A),
        fnv1a(bytes, FNV_OFFSET_B),
        bytes.len() as u32
    )
}

/// The fingerprint of a file's content; `Ok(None)` if the file does not exist.
///
/// # Errors
/// [`StoreError::Io`] if the file exists but cannot be read.
pub fn fingerprint_file(path: &Path) -> Result<Option<String>, StoreError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(fingerprint_bytes(&bytes))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(StoreError::Io {
            path: path.to_path_buf(),
            message: e.to_string(),
        }),
    }
}

/// A short hex hash of a text, used to name project folders.
pub(crate) fn short_hash(text: &str) -> String {
    format!("{:016x}", fnv1a(text.as_bytes(), FNV_OFFSET_A))
}
