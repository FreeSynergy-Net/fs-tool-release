//! Pattern: Strategy as ONE table (the kinds of MSI, `Art`, and what each means for the layout: `Art::kind` is the only `match` over the kinds; `place` maps one RPM destination of a kind to its Windows place).
//!
//! Split from `package_msi` (one responsibility: which kind puts what where). The folder word of a kind below the anchor is the last word of its RPM folder, so the two layouts cannot drift apart.

use crate::package_flows::WORKFLOWS_SHARE;
use crate::package_frontend::FRONTENDS_DIR;
use crate::package_module::{MODULES_LIBEXEC, MODULES_SHARE};
use crate::package_rpm::PROGRAMS_DIR;

/// The kinds of release package that get an MSI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Art {
    App,
    Module,
    Data,
    Frontend,
    /// A resource set (theme, icon set, sound set, flow files): a kind of data package whose folder below the anchor comes from the set kind (`package_set`).
    Set,
}

/// The one folder below `Program Files` that holds every `FreeSynergy` file (the anchor of the starter, `FOLDERID_ProgramFiles` + this word).
pub const ANCHOR_DIR: &str = "FreeSynergy";

/// What makes one `Art`: the ONE table row every function below reads (a new kind is a new row, no other `match`).
struct Kind {
    word: &'static str,
    /// The RPM folder of the kind; its last word is the folder below the anchor (`modules`, `programs`, `frontends`), so the Windows layout cannot drift from the RPM one. `None` for an app (no RPM file list; its files lie in the anchor).
    rpm_base: Option<&'static str>,
    /// The file of the RPM folder that is the program itself (`service` becomes `service.exe`); empty for none.
    own: &'static str,
    /// `inner` (the folder of the package) is the command line `--name`, not the name of the package.
    inner_from_name: bool,
    /// The licence files lie in `licenses\<package>\` (several packages share the folder of one program), not in the folder itself.
    licence_dir: bool,
}

impl Art {
    /// The only place that says which row a kind has (closed set: this `match` is the table).
    fn kind(self) -> &'static Kind {
        match self {
            Self::App => &Kind {
                word: "app",
                rpm_base: None,
                own: "",
                inner_from_name: false,
                licence_dir: false,
            },
            Self::Module => &Kind {
                word: "module",
                rpm_base: Some(MODULES_LIBEXEC),
                own: "service",
                inner_from_name: true,
                licence_dir: false,
            },
            Self::Data => &Kind {
                word: "data",
                rpm_base: Some(PROGRAMS_DIR),
                own: "",
                inner_from_name: false,
                licence_dir: false,
            },
            Self::Frontend => &Kind {
                word: "frontend",
                rpm_base: Some(FRONTENDS_DIR),
                own: "",
                inner_from_name: false,
                licence_dir: true,
            },
            // the entries carry their whole place below the anchor (as an app's), so no `rpm_base`; the licences sit in `licenses\<package>\` like a frontend's
            Self::Set => &Kind {
                word: "set",
                rpm_base: None,
                own: "",
                inner_from_name: false,
                licence_dir: true,
            },
        }
    }

    const ALL: [Self; 5] = [
        Self::App,
        Self::Module,
        Self::Data,
        Self::Frontend,
        Self::Set,
    ];

    /// `app`, `module`, `data` or `frontend`.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.kind().word == word)
    }

    pub(crate) fn word(self) -> &'static str {
        self.kind().word
    }

    /// Does the folder of the package take its name from `--name` (a module: the host name), else from the package?
    #[must_use]
    pub fn inner_from_name(self) -> bool {
        self.kind().inner_from_name
    }

    /// The folders below `ProgramFiles64Folder` (the anchor first) in which the files of the package lie.
    pub(crate) fn root(self, name: &str) -> Vec<String> {
        let mut r = vec![ANCHOR_DIR.to_string()];
        if let Some(base) = self.kind().rpm_base {
            r.extend([last_word(base).to_string(), name.to_string()]);
        }
        r
    }
}

/// The last folder of an RPM path (`/usr/share/freesynergy/frontends` gives `frontends`).
fn last_word(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The Windows place of one RPM destination, `None` for a folder or a file that has no meaning on Windows (`.desktop`).
pub(crate) fn place(art: Art, inner: &str, dest: &str) -> Result<Option<String>, String> {
    let kind = art.kind();
    let base = kind
        .rpm_base
        .map(|b| format!("{b}/{inner}"))
        .ok_or("an app has no RPM file list")?;
    if let Some(rest) = dest.strip_prefix(&format!("{base}/")) {
        return Ok(Some(if !kind.own.is_empty() && rest == kind.own {
            format!("{rest}.exe")
        } else {
            rest.to_string()
        }));
    }
    // the optional flow files of a module (`pack_workflows`): they stay in the module's own folder below the anchor (`workflows\`)
    if art == Art::Module {
        if let Some(rest) = dest.strip_prefix(&format!("{WORKFLOWS_SHARE}/{inner}/")) {
            return Ok(Some(format!("workflows/{rest}")));
        }
    }
    if dest == format!("{MODULES_SHARE}/{inner}.metainfo.xml") {
        return Ok(Some("metainfo.xml".into()));
    }
    if let Some((package, file)) = dest
        .strip_prefix("/usr/share/licenses/")
        .and_then(|r| r.split_once('/'))
    {
        return Ok(Some(if kind.licence_dir {
            format!("licenses/{package}/{file}")
        } else {
            file.into()
        }));
    }
    if dest.ends_with(".desktop") && dest.starts_with("/usr/share/applications/") {
        return Ok(None);
    }
    // a file we know no place for is refused, never dropped silently
    Err(format!("no Windows place for {dest}"))
}
