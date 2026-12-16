//! Pattern: Specification – the order rules of a landing chain as data: which command must have run before which, so a chain
//! file cannot be rearranged into something that publishes before it has looked (checked when the file is loaded).

/// `(command, commands that must stand before it)`. The release chain is fixed against the registry instead.
const NEEDS: &[(&str, &[&str])] = &[
    ("identity", &["head-ff"]),
    ("version", &["head-ff"]),
    ("package-probe", &["head-ff"]),
    ("index-dryrun", &["head-ff"]),
    ("approval", &["head-ff"]),
    ("all-green", &["approval"]),
    ("all-green-main", &["merge-ff"]),
    (
        "merge-ff",
        &["head-ff", "identity", "approval", "all-green"],
    ),
    ("first-tag", &["merge-ff"]),
    (
        "tag",
        &[
            "head-ff",
            "identity",
            "version",
            "approval",
            "merge-ff",
            "first-tag",
            "index-dryrun",
        ],
    ),
    ("ls-remote-proof", &["tag"]),
    ("release-read", &["ls-remote-proof"]),
    (
        "index-run",
        &["index-dryrun", "ls-remote-proof", "release-read"],
    ),
    ("crate-served", &["index-run"]),
];

/// `(command, command that must not stand before it)`: the dry run of the index comes before anything is landed.
const BEFORE: &[(&str, &str)] = &[("index-dryrun", "merge-ff")];

/// Commands that have to stand between another pair: `(command, after, needs one of these between)`.
/// The tag only goes on a `main` whose CI was looked at for the same commit again.
const BETWEEN: &[(&str, &str, &str)] = &[("tag", "merge-ff", "all-green-main")];

/// `(command, command that has to follow it)`: a tag is never the end, its release is read.
const THEN: &[(&str, &str)] = &[("tag", "release-read")];

/// Checks the commands (in plan order) against the rules.
///
/// # Errors
/// A sentence naming the first command whose precondition is missing or stands too late.
pub fn check(commands: &[&str]) -> Result<(), String> {
    for (cmd, then) in THEN {
        let at = commands.iter().position(|c| c == cmd);
        if at.is_some_and(|i| !commands[i..].contains(then)) {
            return Err(format!("{cmd} stands without {then} after it"));
        }
    }
    for (i, c) in commands.iter().enumerate() {
        let before = &commands[..i];
        if let Some((_, late)) = BEFORE
            .iter()
            .find(|(cmd, l)| cmd == c && before.contains(l))
        {
            return Err(format!("{c} stands after {late}: it has to come first"));
        }
        for (cmd, needs) in NEEDS {
            if cmd != c {
                continue;
            }
            for n in *needs {
                if !before.contains(n) {
                    return Err(format!("{c} stands where {n} has not run before"));
                }
            }
        }
        for (cmd, after, between) in BETWEEN {
            if cmd != c {
                continue;
            }
            let from = before.iter().rposition(|b| b == after).unwrap_or(0);
            if !before[from..].contains(between) {
                return Err(format!(
                    "{c} needs {between} again after {after} (the same commit on main)"
                ));
            }
        }
    }
    Ok(())
}
