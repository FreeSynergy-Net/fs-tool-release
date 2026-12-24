//! Pattern: Observer note – how long a stage of the scan took, said in the notes of the run (the run log shows where the minutes go).

use super::ScanReport;

/// A stage that took a second or more is said as a `TIME` note (the run log shows where the minutes go); a quick one is not said. A note only: no decision reads it.
pub(super) fn timing_note(
    report: &mut ScanReport,
    stage: &str,
    what: &str,
    began: std::time::Instant,
) {
    let secs = began.elapsed().as_secs();
    if secs >= 1 {
        report.notes.push(format!("TIME {stage} {what}: {secs} s"));
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn report() -> ScanReport {
        ScanReport {
            entries: 0,
            notes: Vec::new(),
            error: None,
        }
    }

    #[test]
    fn a_slow_stage_is_said_with_its_seconds_and_changes_nothing_else() {
        let mut r = report();
        let began = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
        timing_note(&mut r, "semver", "o/r v1.0.0 fs-x", began);
        assert_eq!(r.notes.len(), 1);
        assert!(r.notes[0].starts_with("TIME semver o/r v1.0.0 fs-x: "));
        assert!(r.error.is_none() && r.entries == 0);
    }

    #[test]
    fn a_quick_stage_is_not_said() {
        let mut r = report();
        timing_note(&mut r, "prepare", "o/r v1.0.0", Instant::now());
        assert_eq!(r.notes.len(), 0);
    }
}
