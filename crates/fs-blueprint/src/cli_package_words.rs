//! Pattern: Builder (the words that belong to `package` only, collected into one value before the general options are read).

use crate::package_msi::Art;
use crate::package_rpm::PAGES_URL;
use crate::parent_source::{ParentSource, ProcessEnv};
use std::path::PathBuf;

/// The words that belong to `package` only; taken out before the general options.
pub(crate) struct Extra {
    pub starter_min: Option<String>,
    pub release: String,
    pub pages: String,
    pub key: Option<PathBuf>,
    pub fingerprint: Option<String>,
    pub version: Option<String>,
    pub source_date: Option<u32>,
    pub binary: Option<PathBuf>,
    pub name: Option<String>,
    pub arch: Option<String>,
    /// `msi KIND`: the files go to an MSI source folder instead of an RPM.
    pub msi: Option<Art>,
    /// `--deb`: the package is written as a `.deb` instead of an `.rpm` (same spec, other container).
    pub deb: bool,
    pub bins: Vec<String>,
    pub product: Option<String>,
    /// `msi app`: the `Cargo.toml` whose `generate-rpm` assets are the extra files of the MSI (`--assets`), and the folder their sources are read from (`--assets-root`, default the working folder).
    pub assets: Option<PathBuf>,
    pub assets_root: Option<PathBuf>,
    /// `module`: where the parent kinds come from (`--parents-dir`, `--parent`).
    pub parents: ParentSource,
}

pub(crate) fn split(words: &[String]) -> Result<(Extra, Vec<String>), String> {
    let mut x = Extra {
        starter_min: None,
        release: "1".into(),
        pages: PAGES_URL.into(),
        key: None,
        fingerprint: None,
        version: None,
        source_date: std::env::var("SOURCE_DATE_EPOCH")
            .ok()
            .and_then(|v| v.parse().ok()),
        binary: None,
        name: None,
        arch: None,
        msi: None,
        deb: false,
        bins: Vec::new(),
        product: None,
        assets: None,
        assets_root: None,
        parents: ParentSource::new(&ProcessEnv),
    };
    let (mut rest, mut it) = (Vec::new(), words.iter());
    while let Some(w) = it.next() {
        let mut v = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{w} needs a value"))
        };
        match w.as_str() {
            "--deb" => x.deb = true,
            "--starter-min" => x.starter_min = Some(v()?),
            "--rpm-release" => x.release = v()?,
            "--pages-url" => x.pages = v()?,
            "--key" => x.key = Some(PathBuf::from(v()?)),
            "--fingerprint" => x.fingerprint = Some(v()?),
            "--pkg-version" => x.version = Some(v()?),
            "--binary" => x.binary = Some(PathBuf::from(v()?)),
            "--name" => x.name = Some(v()?),
            "--arch" => x.arch = Some(v()?),
            "--bin" => x.bins.extend(v()?.split(',').map(str::to_string)),
            "--product" => x.product = Some(v()?),
            "--assets" => x.assets = Some(PathBuf::from(v()?)),
            "--assets-root" => x.assets_root = Some(PathBuf::from(v()?)),
            "--parents-dir" => x.parents.set_store(PathBuf::from(v()?)),
            "--parent" => x
                .parents
                .add_override(PathBuf::from(v()?))
                .map_err(|r| r.to_string())?,
            "--source-date" => {
                x.source_date = Some(
                    v()?.parse()
                        .map_err(|_| "--source-date needs seconds".to_string())?,
                );
            }
            _ => rest.push(w.clone()),
        }
    }
    Ok((x, rest))
}

impl Extra {
    /// The container the words ask for (the RPM unless `--deb`).
    pub(crate) fn format(&self) -> &'static dyn crate::package_format::PackageFormat {
        if self.deb {
            &crate::package_deb::DebFormat
        } else {
            &crate::package_format::RpmFormat
        }
    }
}
