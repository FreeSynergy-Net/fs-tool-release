//! Pattern: Arrange-Act-Assert (the list of the levels gate: shape, the stock and its judgement, the ratchet, the return codes). The findings are in `levels.rs`.

mod levels_support;

use fs_tool_ci::levels::{findings, judge, loosened, run, Data, LevelsArgs};
use fs_tool_ci::repo_graph::Data as Graph;
use levels_support::{checkout, manifest};

#[test]
fn the_shipped_list_parses_and_names_the_registry_crates_as_the_foundation() {
    let d = Data::shipped().unwrap();
    for c in [
        "fs-core-code",
        "fs-core-time",
        "fs-core-value",
        "fs-core-command",
    ] {
        assert!(d.is_foundation(c), "{c}");
    }
    assert!(!d.is_foundation("fs-core-contract"));
    assert!(d.is_root("fs-core-starter", "fs-core-starter"));
    assert_eq!(d.level, "information");
}

#[test]
fn the_stock_keeps_a_finding_and_says_gone_when_it_is_fixed() {
    let list = |level: &str| {
        format!(
            "level = \"{level}\"\nfoundation = [\"fs-core-value\"]\n[[stock]]\nrepo = \"fs-core-object\"\ncrate = \"fs-core-object-host\"\nkind = \"skip-edge\"\ntarget = \"fs-core-contract\"\nowner = \"the object owner\"\ncard = \"host takes the contract through the door\"\n[[stock]]\nrepo = \"fs-core-object\"\ncrate = \"fs-core-object-host\"\nkind = \"skip-edge\"\ntarget = \"fs-core-os\"\nowner = \"the object owner\"\ncard = \"old\"\n"
        )
    };
    let host = manifest(
        "fs-core-object-host",
        "fs-core-contract = \"0.1\"\nfs-core-format-sheet = \"0.1\"\n",
    );
    let d = checkout(&[("Cargo.toml", &host)]);
    let graph = Graph::shipped().unwrap();
    for (level, rc) in [("information", 0), ("red", 1)] {
        let data = Data::parse(&list(level)).unwrap();
        let f = findings(&data, &graph, "fs-core-object", d.path()).unwrap();
        let (lines, got) = judge(&data, "fs-core-object", &f);
        assert_eq!(got, rc, "{lines:?}");
        assert!(lines
            .iter()
            .any(|l| l.contains("stock:") && l.contains("fs-core-contract")));
        assert!(lines
            .iter()
            .any(|l| l.contains("fs-core-format-sheet") && l.contains("not in the stock")));
        assert!(lines
            .iter()
            .any(|l| l.contains("gone:") && l.contains("fs-core-os")));
    }
}

#[test]
fn the_ratchet_refuses_a_new_stock_line_and_lets_the_stock_shrink() {
    let head = "level = \"information\"\nfoundation = [\"fs-core-value\"]\n";
    let line = |t: &str| {
        format!("[[stock]]\nrepo = \"r\"\ncrate = \"c\"\nkind = \"re-export\"\ntarget = \"{t}\"\nowner = \"o\"\ncard = \"k\"\n")
    };
    let base = Data::parse(&format!("{head}{}", line("fs-core-time"))).unwrap();
    let grown = Data::parse(&format!(
        "{head}{}{}",
        line("fs-core-time"),
        line("fs-core-value")
    ))
    .unwrap();
    let shrunk = Data::parse(head).unwrap();
    assert_eq!(loosened(&base, &grown).len(), 1);
    assert_eq!(loosened(&base, &shrunk), Vec::<String>::new());
    assert_eq!(loosened(&base, &base), Vec::<String>::new());
}

#[test]
fn a_bad_list_is_refused() {
    let ok = "foundation = [\"a\"]\n";
    assert!(Data::parse(&format!("level = \"red\"\n{ok}")).is_ok());
    assert!(Data::parse(&format!("level = \"yellow\"\n{ok}")).is_err());
    assert!(Data::parse("level = \"red\"\nfoundation = []\n").is_err());
    let no_card = format!("level = \"red\"\n{ok}[[stock]]\nrepo = \"r\"\ncrate = \"c\"\nkind = \"skip-edge\"\ntarget = \"t\"\nowner = \"o\"\ncard = \" \"\n");
    assert!(Data::parse(&no_card).is_err());
    let no_reason = format!("level = \"red\"\n{ok}[[root]]\nrepo = \"r\"\ncrate = \"c\"\nowner = \"o\"\nreason = \"\"\n");
    assert!(Data::parse(&no_reason).is_err());
    assert!(Data::parse(&format!("level = \"red\"\n{ok}surprise = 1\n")).is_err());
}

#[test]
fn the_run_answers_with_the_return_codes() {
    let m = manifest("fs-core-object-host", "fs-core-contract = \"0.1\"\n");
    let d = checkout(&[("Cargo.toml", &m)]);
    let args = |repo: &str| LevelsArgs {
        repo: Some(repo.into()),
        dir: d.path().into(),
        print_stock: false,
        list_ratchet: false,
    };
    assert_eq!(
        run(&args("fs-core-object")),
        0,
        "information level is green"
    );
    assert_eq!(
        run(&args("some-program")),
        0,
        "a repo outside the new family is not judged"
    );
    assert_eq!(
        run(&args("fs-core-nonexistent")),
        2,
        "a repo of the family that the list does not know is bad input"
    );
}

#[test]
fn the_ratchet_refuses_every_widening_not_only_a_stock_line() {
    let base = |level: &str, foundation: &str, root: &str| {
        Data::parse(&format!(
            "level = \"{level}\"\nfoundation = [{foundation}]\n{root}"
        ))
        .unwrap()
    };
    let root = "[[root]]\nrepo = \"r\"\ncrate = \"c\"\nowner = \"o\"\nreason = \"by design\"\n";
    let strict = base("red", "\"a\"", "");
    // a crate added to the foundation
    assert_eq!(loosened(&strict, &base("red", "\"a\", \"b\"", "")).len(), 1);
    // a root added
    assert_eq!(loosened(&strict, &base("red", "\"a\"", root)).len(), 1);
    // the level lowered from red to information
    assert_eq!(
        loosened(&strict, &base("information", "\"a\"", "")).len(),
        1
    );
    // the other way round and the same list are fine: foundation or root removed, level raised
    let lax = base("information", "\"a\", \"b\"", root);
    assert_eq!(loosened(&lax, &strict), Vec::<String>::new());
    assert_eq!(loosened(&lax, &lax), Vec::<String>::new());
    // all three at once are three rows
    assert_eq!(
        loosened(&strict, &base("information", "\"a\", \"b\"", root)).len(),
        3
    );
}

#[test]
fn the_shipped_stock_is_the_measured_one_with_an_owner_and_a_card_each() {
    let d = Data::shipped().unwrap();
    let count = |repo: &str| d.stock.iter().filter(|s| s.repo == repo).count();
    assert_eq!((count("fs-core-door"), count("fs-core-object")), (3, 5));
    assert_eq!(
        d.stock.len(),
        8,
        "the connector and the starter have no stock: the starter is a root"
    );
    assert!(d
        .stock
        .iter()
        .all(|s| !s.owner.trim().is_empty() && !s.card.trim().is_empty()));
}
