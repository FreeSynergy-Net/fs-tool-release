//! Pattern: Strategy (one [`Platform`] object per target says which C toolchain its check needs; a new target is a new object in [`PLATFORMS`]).

use std::path::Path;

use fs_release_chain::sys::Runner;

use super::command;

/// The lowest Android API level the C parts are compiled for.
const ANDROID_API: u32 = 24;

/// Pattern: Strategy (what one target needs besides its Rust standard library).
pub trait Platform: Sync {
    /// The Rust target triple.
    fn target(&self) -> &'static str;
    /// Environment for cargo, or why the check cannot run here.
    ///
    /// # Errors
    /// The reason, when the C toolchain of the target is missing.
    fn environment(
        &self,
        run: &dyn Runner,
        ndk: Option<&Path>,
    ) -> Result<Vec<(String, String)>, String>;
}

struct Android;
/// An Apple target: needs the SDK of the runner image (`iphoneos`, `iphonesimulator`).
struct Ios {
    target: &'static str,
    sdk: &'static str,
}

/// A target without a C toolchain of its own to look for (host macOS, wasm, FreeBSD): a C part of a crate then fails and shows as a row.
struct Plain(&'static str);

impl Platform for Android {
    fn target(&self) -> &'static str {
        "aarch64-linux-android"
    }

    fn environment(
        &self,
        _: &dyn Runner,
        ndk: Option<&Path>,
    ) -> Result<Vec<(String, String)>, String> {
        let ndk = ndk.ok_or("no Android NDK (ANDROID_NDK_LATEST_HOME is not set)")?;
        let bin = ndk.join("toolchains/llvm/prebuilt/linux-x86_64/bin");
        let cc = bin.join(format!("{}{ANDROID_API}-clang", self.target()));
        if !cc.is_file() {
            return Err(format!("no Android NDK compiler at {}", cc.display()));
        }
        let key = self.target().replace('-', "_");
        let (cc, ndk) = (cc.display().to_string(), ndk.display().to_string());
        Ok(vec![
            ("ANDROID_NDK_HOME".into(), ndk.clone()),
            ("ANDROID_NDK_ROOT".into(), ndk),
            (format!("CXX_{key}"), format!("{cc}++")),
            (format!("CC_{key}"), cc),
            (
                format!("AR_{key}"),
                bin.join("llvm-ar").display().to_string(),
            ),
        ])
    }
}

impl Platform for Plain {
    fn target(&self) -> &'static str {
        self.0
    }

    fn environment(
        &self,
        _: &dyn Runner,
        _: Option<&Path>,
    ) -> Result<Vec<(String, String)>, String> {
        Ok(Vec::new())
    }
}

impl Platform for Ios {
    fn target(&self) -> &'static str {
        self.target
    }

    fn environment(
        &self,
        run: &dyn Runner,
        _: Option<&Path>,
    ) -> Result<Vec<(String, String)>, String> {
        match run.run(&command(
            "xcrun",
            &["--sdk", self.sdk, "--show-sdk-path"],
            None,
            &[],
        )) {
            Ok(o) if o.ok() => Ok(Vec::new()),
            _ => Err(format!("no {} SDK on this runner", self.sdk)),
        }
    }
}

/// iOS without Apple's SDK: enough for `cargo check` of pure Rust; a C part then fails, which is what `--hold` wants to see.
struct IosPureRust;

impl Platform for IosPureRust {
    fn target(&self) -> &'static str {
        "aarch64-apple-ios"
    }

    fn environment(
        &self,
        _: &dyn Runner,
        _: Option<&Path>,
    ) -> Result<Vec<(String, String)>, String> {
        Ok(Vec::new())
    }
}

/// The targets `--hold` can check on a Linux runner.
pub const LINUX_ONLY: &[&dyn Platform] = &[&IosPureRust];

/// The registry of the targets; `data/platform-targets.toml` names the same ones (a test compares them).
pub const PLATFORMS: &[&dyn Platform] = &[
    &Android,
    &Ios {
        target: "aarch64-apple-ios",
        sdk: "iphoneos",
    },
    &Ios {
        target: "aarch64-apple-ios-sim",
        sdk: "iphonesimulator",
    },
    &Plain("aarch64-apple-darwin"),
    &Plain("wasm32-unknown-unknown"),
    &Plain("wasm32-wasip2"),
    &Plain("x86_64-unknown-freebsd"),
];
