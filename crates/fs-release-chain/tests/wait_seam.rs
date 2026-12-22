//! The `Wait` seam of the chain over the ONE monotonic clock of the family (`fs_kernel_types::Monotonic`): the fake only moves its
//! reading, the real one never goes back.
//!
//! Pattern: Specification (what a wait promises: sleeping moves the reading, never backwards).

use std::time::Duration;

use fs_kernel_types::Monotonic;
use fs_release_chain::sys::{FakeWait, SystemWait, Wait};

#[test]
fn a_fake_wait_moves_its_reading_by_what_it_was_asked_to_sleep_and_remembers_it() {
    let wait = FakeWait::default();
    assert_eq!(wait.elapsed(), Duration::ZERO);
    wait.sleep(Duration::from_secs(30));
    wait.sleep(Duration::from_secs(5));
    assert_eq!(wait.elapsed(), Duration::from_secs(35));
    assert_eq!(wait.slept(), Duration::from_secs(35));
}

#[test]
fn the_real_wait_reads_the_monotonic_clock_and_never_goes_back() {
    let wait = SystemWait::new();
    let mut last = wait.elapsed();
    for _ in 0..100 {
        wait.sleep(Duration::from_micros(10));
        let now = wait.elapsed();
        assert!(now >= last, "the reading went back");
        last = now;
    }
    assert!(last >= Duration::from_micros(1000));
}

#[test]
fn a_wait_can_be_used_as_the_monotonic_clock_of_the_family() {
    fn reads(clock: &dyn Monotonic) -> Duration {
        clock.elapsed()
    }
    let wait = FakeWait::default();
    wait.sleep(Duration::from_secs(1));
    assert_eq!(reads(&wait), Duration::from_secs(1));
}
