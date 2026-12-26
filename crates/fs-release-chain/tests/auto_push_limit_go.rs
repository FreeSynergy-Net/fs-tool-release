//! `auto-push`: the go file of the strategy and the day limit. A row both ways for every rule.

use fs_release_chain::auto_push::{
    room, updates_in_events, updates_in_log, utc_secs, Action, Go, Limit,
};

const T: &str = "2026-12-27T12:00:00Z";

#[test]
fn a_time_is_read_exactly_or_refused() {
    assert_eq!(utc_secs("1970-01-02T00:00:00Z"), Ok(86_400));
    assert_eq!(utc_secs("2026-12-27T12:00:00Z"), Ok(1_798_372_800));
    for bad in [
        "2026-12-27 12:00:00Z",
        "2026-12-27T12:00:00",
        "2026-13-27T12:00:00Z",
        "tomorrow",
        "",
    ] {
        assert!(utc_secs(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_repo_entry_covers_only_its_repo_until_it_expires() {
    let go = Go::parse("[[go]]\nrepo = \"fs-x\"\nff = true\nuntil = \"2026-12-27T20:00:00Z\"\n")
        .unwrap();
    let now = utc_secs(T).unwrap();
    assert!(go.permits("fs-x", Action::Ff, now));
    assert!(!go.permits("fs-y", Action::Ff, now));
    assert!(
        !go.permits(
            "fs-x",
            Action::Ff,
            utc_secs("2026-12-27T20:00:00Z").unwrap()
        ),
        "until is exclusive"
    );
}

#[test]
fn all_is_only_in_force_while_its_time_lasts() {
    let go =
        Go::parse("[[go]]\nall = true\npush = true\nuntil = \"2026-12-27T20:00:00Z\"\n").unwrap();
    assert!(go.permits("fs-any", Action::Push, utc_secs(T).unwrap()));
    assert!(!go.permits(
        "fs-any",
        Action::Push,
        utc_secs("2026-12-28T00:00:00Z").unwrap()
    ));
}

#[test]
fn a_broken_go_file_covers_nothing() {
    for bad in [
        "not toml [",
        "[[go]]\nrepo = \"fs-x\"\n",
        "[[go]]\nuntil = \"2026-12-27T20:00:00Z\"\n",
        "[[go]]\nrepo = \"fs-x\"\nall = true\nuntil = \"2026-12-27T20:00:00Z\"\n",
        "[[go]]\nrepo = \"fs-x\"\nuntil = \"soon\"\n",
        "[[go]]\nrepo = \"fs-x\"\nuntil = \"2026-12-27T20:00:00Z\"\nextra = 1\n",
    ] {
        assert!(Go::parse(bad).is_err(), "{bad}");
    }
    assert!(!Go::default().permits("fs-x", Action::Push, 0));
}

#[test]
fn the_limit_is_data_with_a_zero_refused_and_an_override() {
    let l = Limit::parse("per_repo_per_day = 4\n[repo]\nfs-small = 2\n").unwrap();
    assert_eq!((l.of("fs-any"), l.of("fs-small")), (4, 2));
    assert!(Limit::parse("per_repo_per_day = 0\n").is_err());
    assert!(Limit::parse("[repo]\n").is_err());
    assert!(Limit::parse("per_repo_per_day = 4\n[repo]\nfs-x = 0\n").is_err());
}

fn push(r: &str, head: &str, at: &str) -> String {
    format!(
        r#"{{"type":"PushEvent","created_at":"{at}","payload":{{"ref":"{r}","head":"{head}"}}}}"#
    )
}

#[test]
fn events_count_every_ref_update_of_the_day_once() {
    let day = "2026-12-27";
    let events = format!(
        "[{},{},{},{},{}]",
        push("refs/heads/main", "h1", "2026-12-27T01:00:00Z"),
        push("refs/heads/main", "h1", "2026-12-27T01:00:05Z"),
        push("refs/heads/x", "h2", "2026-12-27T02:00:00Z"),
        push("refs/heads/y", "h3", "2026-12-26T23:59:59Z"),
        r#"{"type":"DeleteEvent","created_at":"2026-12-27T03:00:00Z","payload":{"ref":"x","ref_type":"branch"}}"#,
    );
    assert_eq!(updates_in_events(&events, day), Ok(3), "two pushes of different refs and one delete; the same push twice and another day are not counted");
}

#[test]
fn a_branch_created_by_a_push_is_one_update_not_two_and_a_bare_tag_counts() {
    let create = |kind: &str, name: &str| {
        format!(
            r#"{{"type":"CreateEvent","created_at":"2026-12-27T04:00:00Z","payload":{{"ref":"{name}","ref_type":"{kind}"}}}}"#
        )
    };
    let events = format!(
        "[{},{},{}]",
        push("refs/heads/x", "h", "2026-12-27T04:00:00Z"),
        create("branch", "x"),
        create("tag", "v1")
    );
    assert_eq!(updates_in_events(&events, "2026-12-27"), Ok(2));
}

#[test]
fn paged_output_of_gh_is_read_as_a_stream_and_garbage_is_refused() {
    let page = format!("[{}]", push("refs/heads/a", "h", "2026-12-27T01:00:00Z"));
    assert_eq!(
        updates_in_events(&format!("{page}\n{page}"), "2026-12-27"),
        Ok(1)
    );
    assert!(updates_in_events("<html>", "2026-12-27").is_err());
}

#[test]
fn the_own_log_counts_one_line_per_update_of_the_repo_and_day() {
    let log = "2026-12-27T01:00:00Z fs-x refs/heads/main aaa\n2026-12-27T02:00:00Z fs-y refs/heads/main bbb\n2026-12-26T02:00:00Z fs-x refs/heads/main ccc\n";
    assert_eq!(updates_in_log(log, "2026-12-27", "fs-x"), 1);
    assert_eq!(updates_in_log("", "2026-12-27", "fs-x"), 0);
}

#[test]
fn a_landing_needs_two_updates_of_room() {
    assert!(room(2, 4, 2).is_ok());
    assert!(room(3, 4, 2).is_err());
    assert!(room(9, 4, 2).is_err(), "above the limit never panics");
}

#[test]
fn the_boxes_of_an_entry_are_read_and_a_tag_is_off_unless_ticked() {
    let now = utc_secs(T).unwrap();
    let plain = Go::parse("[[go]]\nall = true\nuntil = \"2027-01-31T00:00:00Z\"\n").unwrap();
    for action in [Action::Push, Action::Ff, Action::Tag] {
        assert!(
            !plain.permits("fs-x", action, now),
            "every box is off unless ticked"
        );
    }
    let all = Go::parse("[[go]]\nall = true\npush = true\nff = true\ntag = true\nuntil = \"2027-01-31T00:00:00Z\"\n").unwrap();
    assert!(all.permits("fs-x", Action::Tag, now));
    let no_ff = Go::parse(
        "[[go]]\nrepo = \"fs-x\"\npush = true\nff = false\nuntil = \"2027-01-31T00:00:00Z\"\n",
    )
    .unwrap();
    assert!(no_ff.permits("fs-x", Action::Push, now) && !no_ff.permits("fs-x", Action::Ff, now));
}

#[test]
fn the_go_file_of_the_strategy_reads() {
    let text = "[[go]]\nall = true\npush = true\nff = true\ntag = true\nuntil = \"2027-01-31T00:00:00Z\"\n";
    assert!(Go::parse(text).is_ok());
}
