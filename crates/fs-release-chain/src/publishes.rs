//! Pattern: Specification – does a manifest of one commit publish to our registry? Read from the commit, never the worktree.

use toml::{Table, Value};

use crate::ctx::Ctx;
use crate::git;
use fs_tool_sys::outcome::Stop;

/// The name of our registry in `publish`.
const REGISTRY: &str = "freesynergy";

fn lists(value: Option<&Value>) -> bool {
    value
        .and_then(Value::as_array)
        .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(REGISTRY)))
}

fn section<'a>(table: &'a Table, outer: &str, inner: &str) -> Option<&'a Value> {
    table.get(outer).and_then(|o| o.get(inner))
}

/// The first `Cargo.toml` at `head` whose package publishes to the registry, itself or through `publish.workspace = true`.
///
/// # Errors
/// [`Stop::Red`] when git fails or a manifest that names the registry cannot be parsed.
pub fn to_registry(ctx: &Ctx, head: &str) -> Result<Option<String>, Stop> {
    let dir = &ctx.target.repo_dir;
    let files = git::out(
        ctx,
        dir,
        &["ls-tree", "-r", "--full-tree", "--name-only", head],
    )?;
    let mut manifests = Vec::new();
    for path in files
        .lines()
        .filter(|p| *p == "Cargo.toml" || p.ends_with("/Cargo.toml"))
    {
        let text = git::out(ctx, dir, &["show", &format!("{head}:{path}")])?;
        match text.parse::<Table>() {
            Ok(t) => manifests.push((path.to_string(), t)),
            Err(e) if text.contains(REGISTRY) => {
                return Err(Stop::red(format!("{path} at head: {e}")));
            }
            // Broken on purpose (test data) and no word of the registry: it cannot publish there.
            Err(_) => {}
        }
    }
    let inherited = manifests
        .iter()
        .any(|(_, t)| lists(section(t, "workspace", "package").and_then(|p| p.get("publish"))));
    Ok(manifests
        .into_iter()
        .find(|(_, t)| {
            let publish = section(t, "package", "publish");
            let from_workspace = publish
                .and_then(|p| p.get("workspace"))
                .and_then(Value::as_bool)
                == Some(true);
            lists(publish) || (from_workspace && inherited)
        })
        .map(|(path, _)| path))
}
