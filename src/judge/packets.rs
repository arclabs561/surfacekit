//! Compare two surface packets with a [`PairwiseJudge`].
//!
//! A packet becomes a [`PacketCandidate`]: a fixed-format text summary of its
//! deterministic evidence (scenario, steps, DOM predicates) and the paths of
//! its screenshots. Payloads are read under the conventions in
//! `docs/web-evidence.md`; an item that breaks them is an error, never
//! skipped. Notes are left out on purpose: they are another critic's words,
//! and showing them to the judge would anchor its verdict.

use std::fmt;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::pairwise::{counterbalance, Candidate, Counterbalanced, PairwiseJudge};
use crate::contract::{EvidenceKind, SurfacePacket};

/// A packet evidence item that does not follow the payload conventions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadError {
    pub kind: EvidenceKind,
    /// Index into that kind's payload array, when the item is an array entry.
    pub index: Option<usize>,
    pub reason: &'static str,
}

impl fmt::Display for PayloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.index {
            Some(i) => write!(f, "{}[{i}]: {}", self.kind.as_str(), self.reason),
            None => write!(f, "{}: {}", self.kind.as_str(), self.reason),
        }
    }
}

impl std::error::Error for PayloadError {}

/// Judge input built from one packet. The fields are public so a caller can
/// replace the summary (for an images-only comparison, say) before judging.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketCandidate {
    pub text: String,
    pub images: Vec<PathBuf>,
}

impl PacketCandidate {
    /// Build from `packet`, resolving screenshot paths against `dir` (the
    /// directory the packet was read from). With `step`, keep only the
    /// evidence for that step, so two builds can be compared screen by screen.
    ///
    /// # Errors
    ///
    /// Returns a [`PayloadError`] when a `run_record`, `dom_predicates` or
    /// `screenshots` payload does not follow `docs/web-evidence.md`.
    pub fn from_packet(
        packet: &SurfacePacket,
        dir: &Path,
        step: Option<u64>,
    ) -> Result<Self, PayloadError> {
        let keep =
            |item: &Value| step.is_none() || item.get("step").and_then(Value::as_u64) == step;
        let mut text = format!(
            "scenario: {}\nsurface: {}\n",
            packet.scenario_id,
            packet.surface.as_str()
        );
        if let Some(n) = step {
            let _ = writeln!(text, "step: {n}");
        }
        let mut images = Vec::new();
        for evidence in &packet.evidence {
            match evidence.kind {
                EvidenceKind::RunRecord => {
                    let steps = evidence
                        .payload
                        .get("steps")
                        .and_then(Value::as_array)
                        .ok_or(PayloadError {
                            kind: evidence.kind,
                            index: None,
                            reason: "payload has no steps array",
                        })?;
                    for (i, s) in steps.iter().enumerate() {
                        let n = s.get("n").and_then(Value::as_u64);
                        if step.is_some() && n != step {
                            continue;
                        }
                        let name = s.get("name").and_then(Value::as_str).ok_or(PayloadError {
                            kind: evidence.kind,
                            index: Some(i),
                            reason: "step has no name",
                        })?;
                        let ok = s.get("ok").and_then(Value::as_bool).ok_or(PayloadError {
                            kind: evidence.kind,
                            index: Some(i),
                            reason: "step has no boolean ok",
                        })?;
                        let _ = writeln!(
                            text,
                            "step {} {name}: {}",
                            n.map_or_else(|| "?".to_owned(), |n| n.to_string()),
                            if ok { "ok" } else { "failed" }
                        );
                    }
                }
                EvidenceKind::DomPredicates => {
                    for (i, p) in payload_array(evidence.kind, &evidence.payload)?
                        .iter()
                        .enumerate()
                    {
                        if !keep(p) {
                            continue;
                        }
                        let name = p.get("name").and_then(Value::as_str).ok_or(PayloadError {
                            kind: evidence.kind,
                            index: Some(i),
                            reason: "predicate has no name",
                        })?;
                        let passed =
                            p.get("passed")
                                .and_then(Value::as_bool)
                                .ok_or(PayloadError {
                                    kind: evidence.kind,
                                    index: Some(i),
                                    reason: "predicate has no boolean passed",
                                })?;
                        let _ = writeln!(
                            text,
                            "check {name}: {}",
                            if passed { "passed" } else { "failed" }
                        );
                    }
                }
                EvidenceKind::Screenshots => {
                    for (i, shot) in payload_array(evidence.kind, &evidence.payload)?
                        .iter()
                        .enumerate()
                    {
                        if !keep(shot) {
                            continue;
                        }
                        let path =
                            shot.get("path")
                                .and_then(Value::as_str)
                                .ok_or(PayloadError {
                                    kind: evidence.kind,
                                    index: Some(i),
                                    reason: "screenshot has no path",
                                })?;
                        images.push(dir.join(path));
                    }
                }
                _ => {}
            }
        }
        Ok(Self { text, images })
    }

    #[must_use]
    pub fn as_candidate(&self) -> Candidate<'_> {
        Candidate::new(&self.text).with_images(&self.images)
    }
}

fn payload_array(kind: EvidenceKind, payload: &Value) -> Result<&Vec<Value>, PayloadError> {
    payload.as_array().ok_or(PayloadError {
        kind,
        index: None,
        reason: "payload is not an array",
    })
}

/// Ask the same question of two packets in both orders.
#[must_use]
pub fn compare_packets(
    judge: &dyn PairwiseJudge,
    left: &PacketCandidate,
    right: &PacketCandidate,
) -> Counterbalanced {
    counterbalance(judge, &left.as_candidate(), &right.as_candidate())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::judge::pairwise::{Agreement, JudgeError, Side, Verdict};

    const EXAMPLE: &str = include_str!("../../examples/web-run.packet.json");

    fn example() -> SurfacePacket {
        serde_json::from_str(EXAMPLE).unwrap()
    }

    #[test]
    fn a_packet_becomes_its_checks_and_screenshots() {
        let c = PacketCandidate::from_packet(&example(), Path::new("run"), None).unwrap();
        assert!(
            c.text.contains("scenario: store-checkout-tour"),
            "{}",
            c.text
        );
        assert!(
            c.text.contains("step 4 phone-checkout: failed"),
            "{}",
            c.text
        );
        assert!(
            c.text
                .contains("check no visible text under #footer: failed"),
            "{}",
            c.text
        );
        assert!(
            !c.text.contains("buyer"),
            "notes stay out of the judge's input"
        );
        assert_eq!(
            c.images,
            [
                PathBuf::from("run/shots/01-home.png"),
                PathBuf::from("run/shots/04-phone-checkout.png")
            ]
        );
    }

    #[test]
    fn a_step_keeps_only_that_step() {
        let c = PacketCandidate::from_packet(&example(), Path::new("."), Some(4)).unwrap();
        assert_eq!(c.images, [PathBuf::from("./shots/04-phone-checkout.png")]);
        assert!(!c.text.contains("home"), "{}", c.text);
    }

    #[test]
    fn a_screenshot_without_a_path_is_an_error_not_a_skip() {
        let mut packet = example();
        let shots = packet
            .evidence
            .iter_mut()
            .find(|e| e.kind == EvidenceKind::Screenshots)
            .unwrap();
        shots.payload[1].as_object_mut().unwrap().remove("path");
        let err = PacketCandidate::from_packet(&packet, Path::new("."), None).unwrap_err();
        assert_eq!(err.index, Some(1));
        assert_eq!(err.to_string(), "screenshots[1]: screenshot has no path");
    }

    struct FewerFailures;

    impl PairwiseJudge for FewerFailures {
        fn compare(&self, a: &Candidate<'_>, b: &Candidate<'_>) -> Result<Verdict, JudgeError> {
            let fails = |c: &Candidate<'_>| c.text.matches("failed").count();
            let side = match fails(a).cmp(&fails(b)) {
                std::cmp::Ordering::Less => Side::First,
                std::cmp::Ordering::Greater => Side::Second,
                std::cmp::Ordering::Equal => Side::Tie,
            };
            Ok(Verdict::new(side, "fewer failures"))
        }
    }

    #[test]
    fn two_builds_compare_in_both_orders() {
        let before = PacketCandidate::from_packet(&example(), Path::new("before"), None).unwrap();
        let fixed = example_with_footer_fixed();
        let after = PacketCandidate::from_packet(&fixed, Path::new("after"), None).unwrap();
        let outcome = compare_packets(&FewerFailures, &before, &after);
        assert_eq!(outcome.agreement, Agreement::Consistent);
        assert_eq!(outcome.winner(), Some(Side::Second));
    }

    fn example_with_footer_fixed() -> SurfacePacket {
        serde_json::from_str(
            &EXAMPLE
                .replace("\"passed\": false", "\"passed\": true")
                .replace("\"ok\": false", "\"ok\": true"),
        )
        .unwrap()
    }
}
