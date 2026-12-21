//! Pattern: Arrange-Act-Assert (the lease of a shared wait: one holder, followers, a dead holder is taken over).

use fs_release_chain::reader::{take, Taken};

fn dir() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn the_first_asker_holds_the_second_follows() {
    let d = dir();
    let first = take(d.path(), "o_n-abc", 100, 1_000, 900).unwrap();
    assert!(matches!(first, Taken::Holder(_)));
    match take(d.path(), "o_n-abc", 200, 1_010, 900).unwrap() {
        Taken::Follower { pid, expires } => assert_eq!((pid, expires), (100, 1_900)),
        Taken::Holder(_) => panic!("a live lease must not be taken"),
    }
}

#[test]
fn a_holder_that_died_is_taken_over_after_the_expiry() {
    let d = dir();
    // the waiter takes the lease and is then killed: it never refreshes and never releases
    let dead = take(d.path(), "k", 100, 1_000, 900).unwrap();
    std::mem::forget(dead);
    assert!(matches!(
        take(d.path(), "k", 200, 1_899, 900).unwrap(),
        Taken::Follower { .. }
    ));
    match take(d.path(), "k", 200, 1_901, 900).unwrap() {
        Taken::Holder(_) => {}
        Taken::Follower { .. } => panic!("the lease of a dead holder must be taken over"),
    }
}

#[test]
fn a_live_holder_keeps_the_lease_by_refreshing_it() {
    let d = dir();
    let Taken::Holder(lease) = take(d.path(), "k", 100, 1_000, 900).unwrap() else {
        panic!("holder")
    };
    lease.refresh(1_800, 900);
    assert!(
        matches!(
            take(d.path(), "k", 200, 2_600, 900).unwrap(),
            Taken::Follower { .. }
        ),
        "refreshed to 2700"
    );
    assert!(matches!(
        take(d.path(), "k", 200, 2_701, 900).unwrap(),
        Taken::Holder(_)
    ));
}

#[test]
fn a_released_lease_is_free_and_two_heads_never_share_one() {
    let d = dir();
    let Taken::Holder(lease) = take(d.path(), "a", 100, 1_000, 900).unwrap() else {
        panic!("holder")
    };
    assert!(
        matches!(
            take(d.path(), "b", 200, 1_000, 900).unwrap(),
            Taken::Holder(_)
        ),
        "another head"
    );
    lease.release();
    assert!(matches!(
        take(d.path(), "a", 300, 1_001, 900).unwrap(),
        Taken::Holder(_)
    ));
}
