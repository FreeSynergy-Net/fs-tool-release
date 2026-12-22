//! Pattern: Decorator (a copy that counts, hashes and stops at a hard cap, so the size is limited WHILE streaming and never after a full download).

use std::io::{Read, Write};

use sha2::{Digest, Sha256};

/// What a capped copy wrote.
#[derive(Debug, PartialEq, Eq)]
pub struct Capped {
    /// Bytes written.
    pub size: u64,
    /// Lower-case hex sha256 of exactly the bytes written.
    pub sha256: String,
}

/// Copy `source` to `sink` and hash what was copied; stop at `cap` bytes.
///
/// # Errors
/// The source holds more than `cap` bytes (the copy stops at `cap + 1`, never reading the rest), or a read or write fails.
pub fn copy_capped(
    source: &mut dyn Read,
    sink: &mut dyn Write,
    cap: u64,
) -> Result<Capped, String> {
    let mut hash = Sha256::new();
    let mut size: u64 = 0;
    let mut buf = vec![0u8; 8 * 1024];
    loop {
        let n = source.read(&mut buf).map_err(|e| format!("read: {e}"))?;
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > cap {
            return Err(format!("more than {cap} bytes: refused"));
        }
        hash.update(&buf[..n]);
        sink.write_all(&buf[..n])
            .map_err(|e| format!("write: {e}"))?;
    }
    sink.flush().map_err(|e| format!("write: {e}"))?;
    let sha256 = hash.finalize().iter().fold(String::new(), |mut s, b| {
        use std::fmt::Write as _;
        let _ = write!(s, "{b:02x}");
        s
    });
    Ok(Capped { size, sha256 })
}
