//! Pattern: Arrange-Act-Assert (how findings, profile and stock turn into a result: T1 to T6, T11, T12 of the interface review).

mod support;

use fs_gate::audit::{Audit, Judged};
use fs_gate::check::{Check, Inspection, Means};
use fs_gate::names::{CheckId, Fix, Reason, RepoId, RepoName, RuleText};
use fs_gate::profile::{Allowed, Profiles};
use fs_gate::ratchet::Ratchet;
use fs_gate::stock::Stock;
use fs_gate::subject::Repo;
use support::*;

const BARE_LIB: &str = "pub trait T {}\n";

fn taken(repo: &Repo) -> Stock {
    let (_, report) = judge(repo, "pattern-line", "report", &Stock::default());
    Stock::of(report.stock_entries(repo))
}

#[test]
fn report_profile_lists_and_is_never_red() {
    let dir = one_crate(BARE_LIB);
    let repo = read(&dir, 7);
    for name in ["extends", "pattern-line"] {
        let (judged, report) = judge(&repo, name, "report", &Stock::default());
        assert!(matches!(judged, Judged::NotTaken(n) if n > 0), "{judged:?}");
        assert!(report.to_string().contains("stock not taken"));
    }
}

#[test]
fn taken_stock_is_clean_and_only_a_new_place_is_red() {
    let dir = one_crate(BARE_LIB);
    let stock = taken(&read(&dir, 7));
    let text = stock.text().unwrap();
    assert_eq!(Stock::parse(&text, &ids()).unwrap(), stock);
    let (judged, _) = judge(&read(&dir, 7), "pattern-line", "strict", &stock);
    assert_eq!(judged, Judged::Clean);
    let more = one_crate("pub trait T {}\npub trait Newer {}\n");
    let (judged, _) = judge(&read(&more, 7), "pattern-line", "strict", &stock);
    let Judged::Red(line) = judged else {
        panic!("{judged:?}")
    };
    assert!(line.contains("[Newer]") && !line.contains("[T]"), "{line}");
}

#[test]
fn no_entry_or_no_repo_id_is_red_under_block() {
    let dir = one_crate(BARE_LIB);
    let (judged, _) = judge(&read(&dir, 7), "extends", "strict", &Stock::default());
    assert_eq!(
        judged,
        Judged::Red("stock not taken for o/x/extends".into())
    );
    let stock = taken(&read(&dir, 7));
    let (judged, _) = judge(&read(&dir, 0), "pattern-line", "strict", &stock);
    assert!(matches!(judged, Judged::Red(l) if l.contains("stock not applied")));
    // an entry under id 0 belongs to nobody
    let nobody = taken(&read(&dir, 0));
    let (judged, _) = judge(&read(&dir, 0), "pattern-line", "strict", &nobody);
    assert!(matches!(judged, Judged::Red(l) if l.contains("stock not applied")));
}

#[test]
fn ratchet_lets_places_go_but_never_come() {
    let dir = one_crate(BARE_LIB);
    let base = taken(&read(&dir, 7));
    let more = one_crate("pub trait T {}\npub trait U {}\n");
    let grown = taken(&read(&more, 7));
    assert_eq!(grown.loosened_since(&base).len(), 1);
    assert!(base.loosened_since(&grown).is_empty());
    assert_eq!(Stock::default().loosened_since(&base).len(), 1);
    assert!(base.loosened_since(&Stock::default()).is_empty());
    assert_eq!(base.notes_since(&Stock::default()).len(), 1);
}

#[test]
fn a_renamed_item_is_gone_and_new() {
    let stock = taken(&read(&one_crate(BARE_LIB), 7));
    let renamed = one_crate("pub trait Other {}\n");
    let (judged, report) = judge(&read(&renamed, 7), "pattern-line", "strict", &stock);
    assert!(matches!(judged, Judged::Red(l) if l.contains("[Other]")));
    assert!(report.to_string().contains("1 new, 1 gone"));
}

#[test]
fn unparsable_files_are_never_green() {
    let dir = one_crate("fn (");
    let read = Repo::read(dir.path(), RepoId(7), RepoName("o/x".into()));
    assert!(read.err().is_some_and(|r| r.0.contains("does not parse")));
}

struct NeedsBuild;

impl Check for NeedsBuild {
    fn id(&self) -> CheckId {
        CheckId::new("extends")
    }
    fn rule(&self) -> RuleText {
        RuleText("")
    }
    fn fix(&self) -> Fix {
        Fix("")
    }
    fn means(&self) -> Means {
        Means::Build
    }
    fn inspect(&self, _: &Repo, _: &Allowed) -> Inspection {
        panic!("must not look")
    }
}

#[test]
fn profile_data_is_strict_and_building_needs_a_profile_that_builds() {
    for bad in [
        "[[profile]]\nname = \"a\"\nwarn = [\"typo\"]\n",
        "[[profile]]\nname = \"a\"\nwarn = [\"extends\"]\nblock = [\"extends\"]\n",
        "[[profile]]\nname = \"a\"\n[profile.allow]\nextends = [\"len\"]\n",
        "[[profile]]\nname = \"a\"\n[[profile]]\nname = \"a\"\n",
    ] {
        assert!(Profiles::parse(bad, &ids()).is_err(), "{bad}");
    }
    let dir = one_crate(BARE_LIB);
    let repo = read(&dir, 7);
    let profile = profile("strict");
    let stock = Stock::default();
    let judged = Audit::new(&repo, &profile, &stock).run(&NeedsBuild);
    assert_eq!(judged, Judged::Skipped(Reason("needs build".into())));
}

#[test]
fn shipped_data_parses() {
    use fs_gate::{contracts, profile, stock};
    contracts::Contracts::parse(contracts::EMBEDDED).unwrap();
    Profiles::parse(profile::EMBEDDED, &ids()).unwrap();
    Stock::parse(stock::EMBEDDED, &ids()).unwrap();
}
