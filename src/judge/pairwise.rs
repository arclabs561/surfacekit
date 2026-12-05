//! Order-swapped pairwise judging.
//!
//! Position bias in LLM judges is systematic, not random: the same pair can
//! receive different verdicts when the order changes, and the effect varies by
//! judge and task (Shi et al., 2024). Code judges are additionally sensitive to
//! presentation cues even when the artifact is unchanged (Zhao et al., 2026).
//!
//! A single comparison is therefore not a verdict. This module asks the same
//! question in both orders and reports whether the answers agree. Callers must
//! treat [`Agreement::Inconsistent`] as no winner, not as a tie, and
//! [`Agreement::Unavailable`] as no judgement at all.

use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    First,
    Second,
    Tie,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub side: Side,
    pub rationale: String,
}

impl Verdict {
    #[must_use]
    pub fn new(side: Side, rationale: impl Into<String>) -> Self {
        Self {
            side,
            rationale: rationale.into(),
        }
    }
}

/// One thing being compared: text, and optionally the pictures that show it
/// (screenshots of a web page, renders of a terminal). The judge decides how
/// to present them; the images are paths so this crate never reads or sends
/// them itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate<'a> {
    pub text: &'a str,
    pub images: &'a [PathBuf],
}

impl<'a> Candidate<'a> {
    #[must_use]
    pub const fn new(text: &'a str) -> Self {
        Self { text, images: &[] }
    }

    #[must_use]
    pub const fn with_images(mut self, images: &'a [PathBuf]) -> Self {
        self.images = images;
        self
    }
}

/// Why a judge could not give a verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum JudgeError {
    /// Transport, authentication, rate limit or a provider error status.
    Provider(String),
    /// The provider answered, but not in a form the judge could read.
    InvalidResponse(String),
}

impl fmt::Display for JudgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Provider(why) => write!(f, "judge provider failed: {why}"),
            Self::InvalidResponse(why) => write!(f, "judge answer unreadable: {why}"),
        }
    }
}

impl std::error::Error for JudgeError {}

/// A caller-owned judge. Implementations own transport, prompts, and parsing,
/// and return an error rather than a guessed verdict when they fail.
pub trait PairwiseJudge {
    fn compare(&self, first: &Candidate<'_>, second: &Candidate<'_>)
        -> Result<Verdict, JudgeError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agreement {
    /// Both orders picked the same original candidate.
    Consistent,
    /// The verdict followed the position, so it carries no preference.
    Inconsistent,
    /// Both orders declined to choose.
    Tie,
    /// At least one order failed, so there is no judgement to report.
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counterbalanced {
    /// Verdict for `(left, right)`.
    pub forward: Result<Verdict, JudgeError>,
    /// Verdict for `(right, left)`, mapped back to the original labels.
    pub reverse: Result<Verdict, JudgeError>,
    pub agreement: Agreement,
}

impl Counterbalanced {
    /// A winner is only reported when both orders agree.
    #[must_use]
    pub fn winner(&self) -> Option<Side> {
        match (self.agreement, &self.forward) {
            (Agreement::Consistent, Ok(verdict)) => Some(verdict.side),
            _ => None,
        }
    }
}

/// Ask the same question in both orders.
#[must_use]
pub fn counterbalance(
    judge: &dyn PairwiseJudge,
    left: &Candidate<'_>,
    right: &Candidate<'_>,
) -> Counterbalanced {
    let forward = judge.compare(left, right);
    let reverse = judge.compare(right, left).map(|raw| Verdict {
        side: flip(raw.side),
        rationale: raw.rationale,
    });
    let agreement = match (&forward, &reverse) {
        (Ok(f), Ok(r)) => match (f.side, r.side) {
            (Side::Tie, Side::Tie) => Agreement::Tie,
            (a, b) if a == b => Agreement::Consistent,
            _ => Agreement::Inconsistent,
        },
        _ => Agreement::Unavailable,
    };
    Counterbalanced {
        forward,
        reverse,
        agreement,
    }
}

const fn flip(side: Side) -> Side {
    match side {
        Side::First => Side::Second,
        Side::Second => Side::First,
        Side::Tie => Side::Tie,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct AlwaysFirst;

    impl PairwiseJudge for AlwaysFirst {
        fn compare(&self, _: &Candidate<'_>, _: &Candidate<'_>) -> Result<Verdict, JudgeError> {
            Ok(Verdict::new(Side::First, "first looks better"))
        }
    }

    struct PrefersMarker(&'static str);

    impl PairwiseJudge for PrefersMarker {
        fn compare(
            &self,
            first: &Candidate<'_>,
            second: &Candidate<'_>,
        ) -> Result<Verdict, JudgeError> {
            Ok(if first.text.contains(self.0) {
                Verdict::new(Side::First, "marker present")
            } else if second.text.contains(self.0) {
                Verdict::new(Side::Second, "marker present")
            } else {
                Verdict::new(Side::Tie, "no marker")
            })
        }
    }

    struct AlwaysTie;

    impl PairwiseJudge for AlwaysTie {
        fn compare(&self, _: &Candidate<'_>, _: &Candidate<'_>) -> Result<Verdict, JudgeError> {
            Ok(Verdict::new(Side::Tie, "indistinguishable"))
        }
    }

    /// Answers the first call, fails the second.
    struct FailsSecondCall(Cell<u32>);

    impl PairwiseJudge for FailsSecondCall {
        fn compare(&self, _: &Candidate<'_>, _: &Candidate<'_>) -> Result<Verdict, JudgeError> {
            let n = self.0.get();
            self.0.set(n + 1);
            if n == 0 {
                Ok(Verdict::new(Side::Tie, "looks the same"))
            } else {
                Err(JudgeError::Provider("429 rate limited".into()))
            }
        }
    }

    /// Prefers whichever candidate carries more pictures.
    struct PrefersMoreImages;

    impl PairwiseJudge for PrefersMoreImages {
        fn compare(
            &self,
            first: &Candidate<'_>,
            second: &Candidate<'_>,
        ) -> Result<Verdict, JudgeError> {
            let side = match first.images.len().cmp(&second.images.len()) {
                std::cmp::Ordering::Greater => Side::First,
                std::cmp::Ordering::Less => Side::Second,
                std::cmp::Ordering::Equal => Side::Tie,
            };
            Ok(Verdict::new(side, "image count"))
        }
    }

    #[test]
    fn a_position_biased_judge_reports_no_winner() {
        let outcome = counterbalance(
            &AlwaysFirst,
            &Candidate::new("left"),
            &Candidate::new("right"),
        );
        assert_eq!(outcome.agreement, Agreement::Inconsistent);
        assert_eq!(outcome.winner(), None);
    }

    #[test]
    fn a_content_judge_agrees_across_orders() {
        let judge = PrefersMarker("GOOD");
        let good = Candidate::new("GOOD candidate");
        let bad = Candidate::new("BAD candidate");
        let outcome = counterbalance(&judge, &good, &bad);
        assert_eq!(outcome.agreement, Agreement::Consistent);
        assert_eq!(outcome.winner(), Some(Side::First));

        let outcome = counterbalance(&judge, &bad, &good);
        assert_eq!(outcome.winner(), Some(Side::Second));
    }

    #[test]
    fn two_ties_are_a_tie_not_a_winner() {
        let outcome = counterbalance(&AlwaysTie, &Candidate::new("a"), &Candidate::new("b"));
        assert_eq!(outcome.agreement, Agreement::Tie);
        assert_eq!(outcome.winner(), None);
    }

    #[test]
    fn a_failed_call_is_unavailable_not_a_tie() {
        let judge = FailsSecondCall(Cell::new(0));
        let outcome = counterbalance(&judge, &Candidate::new("a"), &Candidate::new("b"));
        assert_eq!(outcome.agreement, Agreement::Unavailable);
        assert_eq!(outcome.winner(), None);
        assert!(outcome.forward.is_ok());
        assert!(matches!(outcome.reverse, Err(JudgeError::Provider(_))));
    }

    #[test]
    fn images_reach_the_judge_and_follow_the_swap() {
        let shots = [PathBuf::from("before.png"), PathBuf::from("after.png")];
        let with = Candidate::new("page").with_images(&shots);
        let without = Candidate::new("page");
        let outcome = counterbalance(&PrefersMoreImages, &without, &with);
        assert_eq!(outcome.agreement, Agreement::Consistent);
        assert_eq!(outcome.winner(), Some(Side::Second));
    }
}
