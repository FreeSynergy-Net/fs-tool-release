//! Pattern: none (test). The ordering of the units of a scan: dependencies first, the oldest-first rule between the versions of one repo, real cycles held back.

use super::*;

fn tag(v: &str) -> TagInfo {
    TagInfo {
        krate: None,
        name: format!("v{v}"),
        version: Version::parse(v).unwrap(),
        tag_object: String::new(),
        commit: None,
    }
}

fn unit(repo: &str, v: &str, pending: &[&str], deps: &[(&str, &str, &str)]) -> Unit {
    Unit {
        repo: repo.into(),
        tag: tag(v),
        commit: String::new(),
        dir: PathBuf::new(),
        wanted: pending.iter().map(ToString::to_string).collect(),
        pending: pending.iter().map(ToString::to_string).collect(),
        deps: deps
            .iter()
            .map(|(p, n, r)| Dep {
                package: (*p).into(),
                name: (*n).into(),
                req: VersionReq::parse(r).unwrap(),
                registry: "freesynergy".into(),
                dev: false,
            })
            .collect(),
        from_run: Vec::new(),
        part: None,
    }
}

/// The case of fs-kernel-interfaces v0.8.1 + v0.8.2 (C6): the sibling `b` of v0.8.1 is already entered, so 0.8.1 has only `a` pending
/// and `a` requires `b ^0.8.1`; only the 0.8.2 unit offers a `b`. That is no cycle: a tag never needs a later tag of its own repo.
#[test]
fn two_unentered_tags_of_one_repo_are_no_false_cycle() {
    let units = vec![
        unit("r", "0.8.1", &["a"], &[("a", "b", "^0.8.1")]),
        unit("r", "0.8.2", &["a", "b"], &[("a", "b", "^0.8.1")]),
    ];
    let o = order_units(units).unwrap();
    assert!(o.held.is_empty(), "{:?}", o.held);
    let tags: Vec<_> = o.units.iter().map(|u| u.tag.name.clone()).collect();
    assert_eq!(tags, ["v0.8.1", "v0.8.2"]);
}

fn crate_unit(repo: &str, krate: &str, v: &str, deps: &[(&str, &str, &str)]) -> Unit {
    let mut u = unit(repo, v, &[krate], deps);
    u.tag.krate = Some(krate.into());
    u.tag.name = format!("{krate}-v{v}");
    u
}

/// The nine-unit cycle of the index run 51814544403 (fs-kernel-interfaces, per-crate tags at ONE version): the given order is arbitrary, the real
/// dependencies say os before catalogs, person-directory before events and group-directory. Nothing is held back and the real order holds.
#[test]
fn per_crate_tags_of_one_version_are_ordered_by_their_dependencies_only() {
    let units = vec![
        crate_unit("r", "catalogs", "0.11.0", &[("catalogs", "os", "^0.11.0")]),
        crate_unit(
            "r",
            "events",
            "0.11.0",
            &[("events", "person-directory", "^0.11.0")],
        ),
        crate_unit(
            "r",
            "group-directory",
            "0.11.0",
            &[("group-directory", "person-directory", "^0.11.0")],
        ),
        crate_unit("r", "guard-contract", "0.11.0", &[]),
        crate_unit("r", "os", "0.11.0", &[]),
        crate_unit("r", "person-directory", "0.11.0", &[]),
    ];
    let o = order_units(units).unwrap();
    assert!(o.held.is_empty(), "{:?}", o.held);
    let pos = |k: &str| {
        o.units
            .iter()
            .position(|u| u.tag.name.starts_with(k))
            .unwrap()
    };
    assert!(pos("os-") < pos("catalogs-"));
    assert!(pos("person-directory-") < pos("events-"));
    assert!(pos("person-directory-") < pos("group-directory-"));
}

/// A tag of a LATER version still waits for every tag of the nearest older version of its repo.
#[test]
fn a_later_version_still_waits_for_the_older_version_of_its_repo() {
    let units = vec![
        crate_unit("r", "b", "0.12.0", &[]),
        crate_unit("r", "a", "0.11.0", &[]),
        crate_unit("r", "c", "0.11.0", &[]),
    ];
    let o = order_units(units).unwrap();
    let tags: Vec<_> = o.units.iter().map(|u| u.tag.name.clone()).collect();
    assert_eq!(tags.last().unwrap(), "b-v0.12.0", "{tags:?}");
}

fn names(o: &Ordered) -> Vec<String> {
    o.units.iter().map(|u| u.tag.name.clone()).collect()
}

/// The edge goes to ALL units of the nearest older version. Two free units at 0.10.0 and one at 0.11.0: the newer waits for both.
#[test]
fn the_newer_version_waits_for_every_unit_of_the_nearest_older_version() {
    let o = order_units(vec![
        crate_unit("r", "z", "0.11.0", &[]),
        crate_unit("r", "x", "0.10.0", &[]),
        crate_unit("r", "y", "0.10.0", &[]),
    ])
    .unwrap();
    assert_eq!(names(&o).last().unwrap(), "z-v0.11.0", "{:?}", names(&o));
}

/// When one unit of the older version is quarantined (a real cycle), the newer one is held back too, never skipped.
#[test]
fn the_newer_version_is_held_back_when_one_older_unit_is_quarantined() {
    let o = order_units(vec![
        crate_unit("r", "p", "0.10.0", &[("p", "q", "^0.10")]),
        crate_unit("r", "q", "0.10.0", &[("q", "p", "^0.10")]),
        crate_unit("r", "z", "0.11.0", &[]),
    ])
    .unwrap();
    assert!(o.units.is_empty(), "{:?}", names(&o));
    assert!(
        o.held.iter().any(|h| h.contains("dependency cycle")),
        "{:?}",
        o.held
    );
    assert!(
        o.held.iter().any(|h| h.contains("z-v0.11.0")),
        "{:?}",
        o.held
    );
}

/// The order is semver, not text (0.9.0 before 0.10.0), a lockstep tag fits next to per-crate tags, a prerelease comes before its release.
#[test]
fn versions_are_ordered_as_semver() {
    let o = order_units(vec![
        crate_unit("r", "c", "0.11.0", &[]),
        crate_unit("r", "a", "0.9.0", &[]),
        unit("r", "0.10.0", &["l"], &[]),
    ])
    .unwrap();
    assert_eq!(names(&o), ["a-v0.9.0", "v0.10.0", "c-v0.11.0"]);
    let o = order_units(vec![
        crate_unit("r", "a", "0.12.0", &[]),
        crate_unit("r", "a", "0.12.0-rc.1", &[]),
    ])
    .unwrap();
    assert_eq!(names(&o), ["a-v0.12.0-rc.1", "a-v0.12.0"]);
}

/// Units of the SAME version without a dependency between them keep the given order, and a rerun gives the same result.
#[test]
fn same_version_units_without_a_dependency_keep_the_given_order() {
    let given = || {
        vec![
            crate_unit("r", "m", "0.11.0", &[]),
            crate_unit("r", "k", "0.11.0", &[]),
            crate_unit("r", "n", "0.11.0", &[]),
        ]
    };
    let first = names(&order_units(given()).unwrap());
    assert_eq!(first, ["m-v0.11.0", "k-v0.11.0", "n-v0.11.0"]);
    assert_eq!(first, names(&order_units(given()).unwrap()));
}

/// A REAL cycle between two units of one version is still quarantined with the cycle text.
#[test]
fn a_real_cycle_between_equal_version_units_is_still_quarantined() {
    let o = order_units(vec![
        crate_unit("r", "p", "0.11.0", &[("p", "q", "^0.11")]),
        crate_unit("r", "q", "0.11.0", &[("q", "p", "^0.11")]),
        crate_unit("r", "free", "0.11.0", &[]),
    ])
    .unwrap();
    assert_eq!(names(&o), ["free-v0.11.0"]);
    assert!(
        o.held.iter().any(|h| h.contains("dependency cycle")),
        "{:?}",
        o.held
    );
}

#[test]
fn a_really_bad_group_is_held_and_an_unrelated_repo_is_still_ordered() {
    // x needs y and y needs x (two repos, a real cycle); z is unrelated
    let units = vec![
        unit("x", "1.0.0", &["xa"], &[("xa", "ya", "^1")]),
        unit("y", "1.0.0", &["ya"], &[("ya", "xa", "^1")]),
        unit("z", "1.0.0", &["za"], &[]),
    ];
    let o = order_units(units).unwrap();
    assert_eq!(o.units.len(), 1);
    assert_eq!(o.units[0].repo, "z");
    assert!(
        o.held.iter().any(|h| h.contains("dependency cycle")),
        "{:?}",
        o.held
    );
}
