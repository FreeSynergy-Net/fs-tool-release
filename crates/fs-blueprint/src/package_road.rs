//! Pattern: Template method (the hooks of the ONE program package `package_rpm::program_package`; a road says only what differs). This file holds the
//! hooks and the road through the starter (noarch data package with the command `fs-<name>` as a link to the host, ADR 0094); the road with a linked binary is `package_bundle`.

use crate::model::Blueprint;
use crate::package_module::{module_package, FILESYSTEM};
use crate::package_rpm::{needs_package, version_nums, STARTER_WITH_COMMAND};
use crate::rpm_spec::{Link, Req, ReqKind, SpecFile};

/// Template method: what one way of delivering a program puts into the shared package skeleton.
pub(crate) trait ProgramRoad {
    /// The package name.
    fn package(&self, program: &str) -> String;
    /// `noarch`, or the CPU of the binary.
    fn arch(&self) -> &str;
    /// What the package depends on.
    fn requires(&self, bp: &Blueprint) -> Result<Vec<Req>, String>;
    /// Files besides the description of the program.
    fn files(&self, _program: &str) -> Vec<SpecFile> {
        Vec::new()
    }
    /// Links of the package.
    ///
    /// A text when a link would take a name that belongs to somebody else.
    fn links(&self, _program: &str) -> Result<Vec<Link>, String> {
        Ok(Vec::new())
    }
    /// Packages that cannot be installed beside this one.
    fn conflicts(&self, _program: &str) -> Vec<String> {
        Vec::new()
    }
}

/// The host: its package and its binary in `/usr/bin` carry the same name.
const STARTER: &str = "fs-starter";

/// The package `fs-<name>`: data only, started by the installed `fs-starter` with installed modules.
pub(crate) struct StarterRoad<'a> {
    /// The option `--starter-min`.
    pub starter_min: Option<&'a str>,
}

/// The version `fs-starter` must have at least: the highest of [`STARTER_WITH_COMMAND`], `starter_min` of the manifest (`[program]`) and the option `--starter-min` (the option can only raise it, never lower what the manifest says).
fn starter_floor(manifest: Option<&str>, asked: Option<&str>) -> Result<String, String> {
    let mut best = STARTER_WITH_COMMAND.to_string();
    for (what, v) in [
        ("starter_min of the manifest", manifest),
        ("--starter-min", asked),
    ] {
        let Some(v) = v else { continue };
        let (Some(a), Some(b)) = (version_nums(v), version_nums(&best)) else {
            return Err(format!("{what} {v:?} is no version x.y.z"));
        };
        if a > b {
            best = v.to_string();
        }
    }
    Ok(best)
}

impl ProgramRoad for StarterRoad<'_> {
    fn package(&self, program: &str) -> String {
        format!("fs-{program}")
    }

    fn arch(&self) -> &'static str {
        "noarch"
    }

    /// The command `fs-<program>`: a link to the host, which reads the name it was called by (busybox pattern).
    fn links(&self, program: &str) -> Result<Vec<Link>, String> {
        let command = self.package(program);
        if command == STARTER {
            return Err(format!(
                "the program name {program:?} is taken: /usr/bin/{STARTER} is the host itself"
            ));
        }
        Ok(vec![Link {
            dest: format!("/usr/bin/{command}"),
            target: STARTER.into(),
        }])
    }

    /// The `Requires` of the program package, and the weak `Recommends` of its recommended modules and of the recommended frontend.
    fn requires(&self, bp: &Blueprint) -> Result<Vec<Req>, String> {
        let p = &bp.program;
        let mut requires = vec![
            Req {
                name: STARTER.into(),
                at_least: Some(starter_floor(p.starter_min.as_deref(), self.starter_min)?),
                ..Req::default()
            },
            Req {
                name: FILESYSTEM.into(),
                at_least: None,
                ..Req::default()
            },
        ];
        for m in bp.module.iter().filter(|m| needs_package(&m.kind)) {
            // a recommended row of a module another row requires says nothing: one hard `Requires`
            if m.recommended && !bp.only_recommended(&m.name) {
                continue;
            }
            requires.push(Req {
                name: module_package(&m.name)?,
                at_least: Some(m.version.clone()),
                kind: if m.recommended {
                    ReqKind::Recommends
                } else {
                    ReqKind::Requires
                },
            });
        }
        if let Some(name) = crate::package_frontend::recommended_package(bp) {
            // a weak dependency: dnf takes the frontend along, the person may leave it out (`--setopt=install_weak_deps=False`)
            requires.push(Req {
                name,
                at_least: Some(p.version.clone()),
                kind: ReqKind::Recommends,
            });
        }
        Ok(requires)
    }
}
