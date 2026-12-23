//! Pattern: none (test). The flow `frontend-describe` (the LAYOUT of a Frontend as describing data, no function, no connection): existing first, the six steps in order, layout and theme apart, binding not written,
//! the check command of the PUBLISHED host, missing components as cards with a crop, the gaps as cards (no script, no Python in the flow), the sheet per program with the honest comparison (no verdict per picture), gaps L1 to L7 with target lanes, the copy block rule. Structure test only (user's depth of checking 24.11.: no mutant chains).
#![cfg(unix)] // the test runs stubs and links of a Unix system (fake executables, symlinks)

mod support;
use support::workflows::{in_order, read, step_body, step_names};

fn flow_is_sound(text: &str) -> bool {
    let order = [
        "existing-check",
        "existing-check-check",
        "existing-check-again",
        "existing-switch",
        "pictures-fetch",
        "pictures-switch",
        "dossier",
        "arrangement-read",
        "menu-tree",
        "menu-tree-switch",
        "layout-write",
        "menu-complete",
        "menu-complete-again",
        "theme-write",
        "frontend-only-components",
        "frontend-only-components-switch",
        "frontend-finding-talk",
        "missing-components-report",
        "host-fetch",
        "host-switch",
        "check-command",
        "check-command-again",
        "picture-side-by-side",
        "picture-guard",
        "picture-again",
        "comparison",
        "foreign-pictures-check",
        "foreign-pictures-switch",
        "report",
        "abort",
        "escalation",
    ];
    in_order(text, &order)
        && step_body(text, "existing-check").contains("MANDATORY FIRST STEP")
        && step_body(text, "existing-check-again").contains("then: escalation")
        && step_body(text, "existing-switch").contains("$context.finding.extend")
        && step_body(text, "existing-switch")
            .contains("without-result:\n            then: escalation")
        && step_body(text, "pictures-fetch").contains("fs-capture shot --title")
        && step_body(text, "pictures-switch").contains("then: dossier")
        && step_body(text, "pictures-switch").contains("without-result:\n            then: escalation")
        && step_body(text, "dossier").contains("name: dossier")
        && step_body(text, "dossier").contains("then: pictures-fetch")
        && step_body(text, "arrangement-read").contains("ARRANGEMENT")
        && step_body(text, "layout-write").contains("forms/<ansicht>.toml")
        && step_body(text, "layout-write").contains("no data source, no command, no right")
        && step_body(text, "layout-write").contains("never a fake source")
        && step_body(text, "menu-tree").contains("[MENUES-IMMER-MIT]")
        && step_body(text, "menu-tree").contains("menus.md")
        && step_body(text, "menu-tree").contains("NO command, NO right, NO colour")
        && step_body(text, "menu-tree-switch").contains("then: escalation")
        && step_body(text, "menu-tree-switch").contains("then: layout-write")
        && step_body(text, "layout-write").contains("$context.menuepruef.order")
        && step_body(text, "layout-write").contains("menu: ${ $context.menu }")
        && step_body(text, "menu-complete").contains("Menübaum des Vorbilds vollständig übernommen")
        && step_body(text, "menu-complete").contains("LOCKED entries included")
        && step_body(text, "menu-complete").contains("missing")
        && step_body(text, "menu-complete").contains(".menue-vollstaendig-runde")
        && step_body(text, "menu-complete-again").contains(
            "runden:\n            when: '${ $context.menuepruef.red == true and ($context.menuepruef.round // 0) >= 3 }'\n            then: escalation",
        )
        && step_body(text, "menu-complete-again").contains(
            "red:\n            when: '${ $context.menuepruef.red == true }'\n            then: layout-write",
        )
        && step_body(text, "menu-complete-again").contains("without-result:\n            then: escalation")
        && text.contains("(13) [MENUES-IMMER-MIT]")
        && step_body(text, "theme-write").contains("style layer of ADR 0074")
        && step_body(text, "theme-write").contains("WITHOUT touching `forms/*.toml`")
        && step_body(text, "frontend-only-components").contains("gate: opus-yes")
        && step_body(text, "frontend-only-components-switch").contains(">= 3 }")
        && step_body(text, "host-fetch").contains("gh release download")
        && step_body(text, "host-fetch").contains("never a locally built binary")
        && step_body(text, "check-command").contains("--check --description")
        && step_body(text, "check-command-again").contains(">= 3")
        && step_body(text, "picture-side-by-side").contains("--picture")
        && !step_body(text, "picture-side-by-side").contains("--sample-data")
        && step_body(text, "comparison").contains("NO verdict of the user per picture")
        && step_body(text, "comparison").contains("missing | anders | gleich")
        && !text.contains("name: picture-acceptance")
        && step_body(text, "picture-side-by-side").contains("bilder/layout/<programm>/")
        && step_body(text, "host-fetch").contains("Gap L7")
        && text.contains("L7 Host/component state fetch")
        && text.contains("TO CLARIFY FIRST")
        && text.contains("NO parallel tree")
        && text.contains("NEED NO HOST")
        && text.contains(".scratch/katalog-plan/bilder/<programm>/vorbild/")
        && step_body(text, "check-command-again").contains("l5-form-without-source")
        && text.contains("Target lane: C1")
        && step_body(text, "missing-components-report").contains("picture crop to lane C")
        && step_body(text, "missing-components-report").contains("never a new `[x]` line")
        && step_body(text, "missing-components-report").contains("Befehl fehlt in Modul X")
        && text.contains("[KOPIERBLOCK-OFFENE-SHELL]")
        && text.contains("NO own script, NO Python")
        && text.contains("ONLY LAYOUT")
        && text.contains("REALITY INSTEAD OF TESTS")
        && text.contains("[FREMDBILDER-NIE-INS-REPO]")
        && step_body(text, "pictures-fetch").contains("Writes ONLY to `.scratch`")
        && step_body(text, "picture-side-by-side")
            .contains("stays LOCAL under `.scratch/katalog-plan/bilder/layout/<programm>/`")
        && step_body(text, "foreign-pictures-check").contains("git diff --name-only")
        && step_body(text, "foreign-pictures-check").contains("a FINDING")
        && step_body(text, "foreign-pictures-check").contains("as: '${ $context + { foreign_pictures: . } }'")
        && step_body(text, "foreign-pictures-check").contains("git merge-base origin/main HEAD")
        && step_body(text, "foreign-pictures-switch").contains("$context.foreign_pictures.round")
        && step_body(text, "foreign-pictures-switch").contains("then: escalation")
        && step_body(text, "foreign-pictures-switch").contains("green:\n            when: '${ $context.foreign_pictures.red == false }'\n            then: report")
        // no way to the report without the picture check
        && step_body(text, "host-switch").contains("then: foreign-pictures-check")
        && step_body(text, "check-command-again").contains("then: foreign-pictures-check")
        && !step_body(text, "host-switch").contains("then: report")
        && !step_body(text, "check-command-again").contains("then: report")
}

/// [MENUES-IMMER-MIT] mutants: each one must make `flow_is_sound` red (a panic counts as red too).
#[test]
fn menu_mutants_are_all_red() {
    let base = read("frontend-describe");
    assert!(flow_is_sound(&base));
    let red = |t: &str| !std::panic::catch_unwind(|| flow_is_sound(t)).unwrap_or(false);
    let mutants = [
        // Schritt fehlt: the check step is renamed away
        base.replacen("  - menu-complete:\n", "  - menue-pruefung-x:\n", 1),
        // Prüfung fehlt: the switch of the check is gone
        base.replacen("  - menu-complete-again:\n", "  - menue-switch-x:\n", 1),
        // Rücksprung > 2: the loop limit is raised
        base.replacen(
            "$context.menuepruef.round // 0) >= 3",
            "$context.menuepruef.round // 0) >= 9",
            1,
        ),
        // Eskalation fehlt: the third red round no longer goes to eskalation
        base.replacen(
            "($context.menuepruef.round // 0) >= 3 }'\n            then: escalation",
            "($context.menuepruef.round // 0) >= 3 }'\n            then: layout-write",
            1,
        ),
    ];
    for (i, m) in mutants.iter().enumerate() {
        assert_ne!(m, &base, "mutant {i} changed nothing");
        assert!(red(m.as_str()), "mutant {i} is not red");
    }
}

#[test]
fn frontend_describe_is_layout_only_data_with_the_published_host_and_cards_for_the_gaps() {
    assert!(flow_is_sound(&read("frontend-describe")));
}

#[test]
fn the_flow_calls_no_script_and_no_python_and_names_the_commands_of_our_programs() {
    let t = read("frontend-describe");
    assert!(!t.contains("python") && !t.contains(".py\"") && !t.contains("run:\n        shell"));
    assert!(step_body(&t, "check-command").contains("--check"));
    assert!(t.contains("NO `set -e`, NO `set -u`, NO `set -o pipefail`"));
}

#[test]
fn foreign_picture_check_looks_at_every_commit_and_never_uses_a_deleting_commit() {
    for file in ["frontend-describe", "dossier"] {
        let body = step_body(&read(file), "foreign-pictures-check");
        assert!(body.contains("git log --diff-filter=A --name-only --format= $(git merge-base origin/main HEAD)..HEAD"));
        assert!(body.contains("EVERY commit of the range"));
        assert!(body.contains("NEVER a deleting commit"));
        assert!(body.contains("not yet pushed commits"));
        assert!(body.contains("case-insensitive"));
        for ext in ["tif", "avif", "heic", "heif", "jxl", "pdf"] {
            assert!(body.contains(ext), "missing extension {ext}");
        }
        assert!(body.contains("gepusht-red"));
    }
}

#[test]
fn foreign_pictures_never_go_into_a_repo_in_both_flows() {
    let d = read("dossier");
    assert!(d.contains("[FREMDBILDER-NIE-INS-REPO]"));
    assert!(step_body(&d, "foreign-pictures-check").contains("a FINDING"));
    assert!(in_order(
        &d,
        &[
            "building-block-assignment-again",
            "foreign-pictures-check",
            "publish"
        ]
    ));
}

/// A word `w` stands in `body` as a whole word (not a part of a longer name).
fn has_word(body: &str, w: &str) -> bool {
    body.match_indices(w).any(|(i, _)| {
        let before = body[..i].chars().next_back();
        let after = body[i + w.len()..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
        edge(before) && edge(after)
    })
}

/// Every switch reads only fields of `$context.<name>.<field>` that the summary of the step which exports `<name>` fixes
/// (the same error as form-neu M1: a field nobody sets makes the branch dead).
#[test]
fn every_switch_reads_only_fields_the_producing_step_fixes() {
    for file in ["frontend-describe", "dossier"] {
        let text = read(file);
        let mut producer = std::collections::HashMap::new();
        for step in step_names(&text) {
            let body = step_body(&text, &step);
            if let Some(rest) = body.split("as: '${ $context + { ").nth(1) {
                producer.insert(rest.split(':').next().unwrap().to_string(), step.clone());
            }
        }
        let mut checked = 0;
        for step in step_names(&text) {
            let body = step_body(&text, &step);
            if !body.trim_start().starts_with("switch:") {
                continue;
            }
            for when in body.lines().filter(|l| l.trim_start().starts_with("when:")) {
                for read_ in when.split("$context.").skip(1) {
                    let mut parts =
                        read_.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'));
                    let mut path = parts.next().unwrap().split('.');
                    let (name, field) = (path.next().unwrap(), path.next());
                    let Some(field) = field else { continue };
                    let prod = producer
                        .get(name)
                        .unwrap_or_else(|| panic!("{file}/{step}: no step exports `{name}`"));
                    assert!(
                        has_word(&step_body(&text, prod), field),
                        "{file}/{step} reads `{name}.{field}`, but `{prod}` does not fix it in its output"
                    );
                    checked += 1;
                }
            }
        }
        assert!(checked >= 5, "{file}: too few reads checked ({checked})");
    }
}
