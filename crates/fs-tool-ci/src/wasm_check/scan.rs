//! Pattern: Scanner (rule R7: OS tokens in the source of a wasm-listed package, outside items under a unix, windows, the target-os cfg or the test cfg).

const TOKENS: [&str; 9] = [
    "std::os::",
    "libc::",
    "rustix",
    "windows_sys",
    "/proc",
    "\\\\.\\pipe",
    "UnixStream",
    "UnixListener",
    "std::process::",
];

fn gated(line: &str) -> bool {
    let l = line.trim();
    (l.starts_with("#[cfg(") || l.starts_with("#![cfg("))
        && ["unix", "windows", "target_os", "test"]
            .iter()
            .any(|k| l.contains(k))
        && !l.contains("not(")
}

/// The hits of one file as `(line number, token)`. A gated item is skipped (its braces, or up to its `;`); comments are skipped.
#[must_use]
pub fn os_hits(text: &str) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    let mut skip_depth: Option<i64> = None;
    let mut armed = false;
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split("//").next().unwrap_or_default();
        if skip_depth.is_none() {
            if gated(line) {
                armed = true;
                if line.trim().starts_with("#![") {
                    return out;
                }
                continue;
            }
            if armed && line.trim().starts_with("#[") {
                continue;
            }
            if armed {
                armed = false;
                let opens = i64::try_from(line.matches('{').count()).unwrap_or(0);
                let closes = i64::try_from(line.matches('}').count()).unwrap_or(0);
                if opens > closes {
                    skip_depth = Some(opens - closes);
                }
                continue;
            }
            for t in TOKENS {
                if line.contains(t) {
                    out.push((n + 1, t));
                }
            }
        } else if let Some(d) = skip_depth {
            let opens = i64::try_from(line.matches('{').count()).unwrap_or(0);
            let closes = i64::try_from(line.matches('}').count()).unwrap_or(0);
            let d = d + opens - closes;
            skip_depth = if d > 0 { Some(d) } else { None };
        }
    }
    out
}
