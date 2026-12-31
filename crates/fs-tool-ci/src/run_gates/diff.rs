//! Pattern: Value Object + pure function (what one gate run printed, read back from its output, and the differences of two runs for the shadow mode).
//!
//! Compared (R4): the names of the steps that ran (in order), the rc per step, the finding lines, the rc of the run. Not compared: the timing table,
//! the evidence block, the skip lines. The PID in a guard snapshot path (`snap.<pid>`) differs between two runs by nature and is masked.

/// What a run printed that the shadow compares.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Printed {
    /// `(step, rc)` of every `gate <step>: rc=<rc>` line, in order.
    pub steps: Vec<(String, i32)>,
    /// The text after `gates-finding: `.
    pub findings: Vec<String>,
}

/// Reads the compared lines of one output.
#[must_use]
pub fn read_printed(output: &str) -> Printed {
    let mut printed = Printed::default();
    for line in output.lines() {
        if let Some(finding) = line.strip_prefix("gates-finding: ") {
            printed.findings.push(mask_pid(finding));
        } else if let Some((name, rc)) = line
            .strip_prefix("gate ")
            .and_then(|rest| rest.split_once(": rc="))
        {
            if !name.is_empty() && !name.contains(' ') {
                if let Ok(rc) = rc.trim().parse() {
                    printed.steps.push((name.to_string(), rc));
                }
            }
        }
    }
    printed
}

/// `snap.<digits>` becomes `snap.<pid>`.
#[must_use]
pub fn mask_pid(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("snap.") {
        out.push_str(&rest[..at + 5]);
        rest = &rest[at + 5..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            out.push_str("<pid>");
            rest = &rest[digits..];
        }
    }
    out.push_str(rest);
    out
}

/// `name#n` for the n-th run of a step name (a name may run twice, e.g. a landing and an audit profile).
fn numbered(steps: &[(String, i32)]) -> Vec<(String, i32)> {
    let mut seen: Vec<&str> = Vec::new();
    steps
        .iter()
        .map(|(name, rc)| {
            let n = seen.iter().filter(|s| **s == name.as_str()).count();
            seen.push(name);
            let key = if n == 0 {
                name.clone()
            } else {
                format!("{name}#{}", n + 1)
            };
            (key, *rc)
        })
        .collect()
}

/// Every difference between the old and the new run, one line each (without the `shadow-diff: ` prefix).
#[must_use]
pub fn differences(old: &Printed, new: &Printed, old_rc: i32, new_rc: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let (old_steps, new_steps) = (numbered(&old.steps), numbered(&new.steps));
    for (name, rc) in &old_steps {
        match new_steps.iter().find(|(n, _)| n == name) {
            None => lines.push(format!("step only in the old run: {name} (rc={rc})")),
            Some((_, other)) if other != rc => {
                lines.push(format!("rc of {name}: old {rc}, new {other}"));
            }
            Some(_) => {}
        }
    }
    for (name, rc) in &new_steps {
        if !old_steps.iter().any(|(n, _)| n == name) {
            lines.push(format!("step only in the new run: {name} (rc={rc})"));
        }
    }
    let common = |a: &[(String, i32)], b: &[(String, i32)]| -> Vec<String> {
        a.iter()
            .filter(|(n, _)| b.iter().any(|(m, _)| m == n))
            .map(|(n, _)| n.clone())
            .collect()
    };
    let (old_order, new_order) = (
        common(&old_steps, &new_steps),
        common(&new_steps, &old_steps),
    );
    if old_order != new_order {
        lines.push(format!(
            "step order: old {}, new {}",
            old_order.join(","),
            new_order.join(",")
        ));
    }
    for f in &old.findings {
        if !new.findings.contains(f) {
            lines.push(format!("finding only in the old run: {f}"));
        }
    }
    for f in &new.findings {
        if !old.findings.contains(f) {
            lines.push(format!("finding only in the new run: {f}"));
        }
    }
    if old_rc != new_rc {
        lines.push(format!("rc of the run: old {old_rc}, new {new_rc}"));
    }
    lines
}
