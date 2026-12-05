//! Deterministic checks and provider-neutral judge adapters.
//!
//! The judge layer never owns a provider client. Callers implement
//! [`model::JudgeModel`] and supply the observer prompt as data, so provider
//! credentials, endpoints, and evaluation methodology stay with the consumer.
//!
//! The `pairwise` feature carries the judge seam alone ([`model`],
//! [`pairwise`], [`packets`], [`memory`]) with no terminal dependencies, for browser or
//! other non-terminal surfaces. The `judge` feature adds the terminal checks
//! and the recursive observer.

#[cfg(feature = "judge")]
pub mod checks;
pub mod memory;
pub mod model;
pub mod packets;
pub mod pairwise;
#[cfg(feature = "judge")]
pub mod recursive_observer;

#[cfg(feature = "judge")]
pub use checks::deterministic_checks;
pub use memory::{ConversationMemory, TurnSummary};
pub use model::{JudgeModel, JudgeOutcome, Persona};
pub use packets::{compare_packets, PacketCandidate, PayloadError};
pub use pairwise::{
    counterbalance, Agreement, Candidate, Counterbalanced, JudgeError, PairwiseJudge, Side, Verdict,
};
#[cfg(feature = "judge")]
pub use recursive_observer::{observe, observe_with_keys, ObserverKeys, RecursiveReview};
