//! Pattern: Strategy – the question "which child targets apply to this package?" is asked of ONE trait (`TargetSource`). Today
//! `DataTargets` answers from `data/run-targets.toml`; the OS object (fs-kernel-os) will be the second implementation and
//! replaces it. The workflow code never names a platform family.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::runs::RunError;
use fs_tool_sys::slug;

/// The file, relative to the release checkout.
pub const FILE: &str = "data/run-targets.toml";

/// The platform family of a child run (`unix-like`, `windows`, ...): a word the source lists, never a free string.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Target(String);

impl Target {
    /// # Errors
    /// `err.target` (with the list of families) when the source does not know the word.
    pub fn parse(word: &str, source: &dyn TargetSource) -> Result<Target, RunError> {
        source
            .find(word)
            .ok_or_else(|| RunError::new("err.target", &[word, &source.listing()]))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Who says which targets a package has.
pub trait TargetSource {
    /// The family of `word`, `None` when the source does not know it.
    fn find(&self, word: &str) -> Option<Target>;

    /// The families that apply to the package of `repo` (a slug or a name), in the order of the source.
    fn applicable(&self, repo: &str) -> Vec<Target>;

    /// True when a child of `target` has to be green for the parent to be done.
    fn is_required(&self, target: &Target) -> bool;

    /// Every family the source knows, for a sentence.
    fn listing(&self) -> String;
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Family {
    word: String,
    required: bool,
    default: bool,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Package {
    name: String,
    families: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct File {
    family: Vec<Family>,
    #[serde(default)]
    package: Vec<Package>,
}

/// The interim source: the rows of `data/run-targets.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataTargets {
    file: File,
}

impl DataTargets {
    /// # Errors
    /// `err.io` when the file cannot be read, `err.profile` when it is damaged or a package row names an unknown family.
    pub fn load(release_dir: &Path) -> Result<DataTargets, RunError> {
        let path = release_dir.join(FILE);
        let text = fs::read_to_string(&path)
            .map_err(|e| RunError::new("err.io", &[&path.display().to_string(), &e.to_string()]))?;
        DataTargets::parse(&text).map_err(|e| RunError::new("err.profile", &[&e]))
    }

    /// # Errors
    /// A sentence when the text is not the list, has no family, or a package names a family that is not listed.
    pub fn parse(text: &str) -> Result<DataTargets, String> {
        let file: File = toml::from_str(text).map_err(|e| e.to_string())?;
        if file.family.is_empty() {
            return Err("no [[family]] listed".into());
        }
        for package in &file.package {
            if let Some(bad) = package
                .families
                .iter()
                .find(|w| !file.family.iter().any(|f| &f.word == *w))
            {
                return Err(format!(
                    "package {} names the unknown family {bad}",
                    package.name
                ));
            }
        }
        Ok(DataTargets { file })
    }
}

impl TargetSource for DataTargets {
    fn find(&self, word: &str) -> Option<Target> {
        self.file
            .family
            .iter()
            .find(|f| f.word == word)
            .map(|f| Target(f.word.clone()))
    }

    fn applicable(&self, repo: &str) -> Vec<Target> {
        let name = slug::name(repo);
        let listed = self
            .file
            .package
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name));
        self.file
            .family
            .iter()
            .filter(|f| listed.map_or(f.default, |p| p.families.contains(&f.word)))
            .map(|f| Target(f.word.clone()))
            .collect()
    }

    fn is_required(&self, target: &Target) -> bool {
        self.file
            .family
            .iter()
            .any(|f| f.word == target.0 && f.required)
    }

    fn listing(&self) -> String {
        self.file
            .family
            .iter()
            .map(|f| f.word.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::{DataTargets, Target, TargetSource};

    const SAMPLE: &str = "[[family]]\nword = \"unix-like\"\nrequired = true\ndefault = true\n[[family]]\nword = \"web\"\nrequired = false\ndefault = false\n[[package]]\nname = \"fs-site\"\nfamilies = [\"web\"]\n";

    #[test]
    fn families_come_from_the_rows_and_a_package_row_replaces_the_default() {
        let source = DataTargets::parse(SAMPLE).unwrap();
        let words = |repo: &str| -> Vec<String> {
            source
                .applicable(repo)
                .iter()
                .map(|t| t.as_str().to_string())
                .collect()
        };
        assert_eq!(words("Org/fs-demo"), vec!["unix-like"]);
        assert_eq!(words("Org/FS-site"), vec!["web"]);
        let web = Target::parse("web", &source).unwrap();
        assert!(!source.is_required(&web));
        assert!(Target::parse("amiga", &source).is_err());
    }

    #[test]
    fn a_package_row_with_an_unknown_family_is_refused() {
        let bad = format!("{SAMPLE}[[package]]\nname = \"x\"\nfamilies = [\"amiga\"]\n");
        assert!(DataTargets::parse(&bad).is_err());
        assert!(DataTargets::parse("package = []\n").is_err());
    }
}
