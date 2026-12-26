//! Pattern: Value object (the stable id of a sample record: a pure function of its kind key and its name; never random, never the clock).
//!
//! The id is `<kind>-<words of the name>`: lower-case ASCII letters and digits, every other run of characters one `-`. A name with no such
//! character (only other scripts) gets the 64-bit FNV-1a hash of its bytes in hex instead, so it is still stable and still readable.

/// The FNV-1a 64 offset basis and prime (fixed by the algorithm: changing them changes every id ever written).
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(FNV_OFFSET, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
    })
}

/// The words of `text`: lower-case ASCII letters and digits, runs of anything else as one `-`, none at either end.
fn words(text: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            if gap && !out.is_empty() {
                out.push('-');
            }
            out.push(c.to_ascii_lowercase());
            gap = false;
        } else {
            gap = true;
        }
    }
    out
}

/// The id of the record called `name` of the kind with the key `kind`.
#[must_use]
pub fn record_id(kind: &str, name: &str) -> String {
    let part = words(name);
    if part.is_empty() {
        format!("{}-{:016x}", words(kind), fnv1a(name.as_bytes()))
    } else {
        format!("{}-{part}", words(kind))
    }
}
