//! Pluggable verification checks.
//!
//! Every check implements the `HumanCheck` trait, so new heuristics
//! (TLS fingerprinting, mouse-entropy scoring, etc.) can be dropped in
//! without touching the verification pipeline itself.

use crate::pow::verify_pow;
use crate::session::Session;
use serde::Deserialize;

/// Payload submitted by the client when claiming to have solved the gate.
#[derive(Debug, Deserialize)]
pub struct Submission {
    pub session_id: String,
    pub pow_nonce: String,
    /// Value of the hidden honeypot field. Must be empty for humans.
    pub honeypot_value: String,
    /// Milliseconds elapsed between challenge issuance and submission,
    /// as measured by the client.
    pub elapsed_ms: u64,
}

/// Result of a single check.
pub struct CheckOutcome {
    pub passed: bool,
    pub reason: &'static str,
}

/// Common interface for all verification checks.
pub trait HumanCheck {
    fn name(&self) -> &'static str;
    fn run(&self, session: &Session, submission: &Submission) -> CheckOutcome;
}

/// Checks that the submitted PoW nonce actually solves the issued challenge.
pub struct ProofOfWorkCheck;

impl HumanCheck for ProofOfWorkCheck {
    fn name(&self) -> &'static str {
        "proof_of_work"
    }

    fn run(&self, session: &Session, submission: &Submission) -> CheckOutcome {
        let passed = verify_pow(
            &session.pow_challenge,
            &submission.pow_nonce,
            session.pow_difficulty,
        );
        CheckOutcome {
            passed,
            reason: "invalid or missing proof-of-work solution",
        }
    }
}

/// Checks that the hidden honeypot field was left untouched.
/// Real users never see or fill it; naive bots that auto-fill every
/// input on the page will trip this check.
pub struct HoneypotCheck;

impl HumanCheck for HoneypotCheck {
    fn name(&self) -> &'static str {
        "honeypot"
    }

    fn run(&self, _session: &Session, submission: &Submission) -> CheckOutcome {
        CheckOutcome {
            passed: submission.honeypot_value.is_empty(),
            reason: "honeypot field was filled in",
        }
    }
}

/// Checks that a plausible amount of time passed between issuing the
/// challenge and receiving the answer. Catches scripts that fetch the
/// challenge and instantly reply.
pub struct TimingCheck {
    pub min_elapsed_ms: u64,
    pub max_elapsed_ms: u64,
}

impl HumanCheck for TimingCheck {
    fn name(&self) -> &'static str {
        "timing"
    }

    fn run(&self, _session: &Session, submission: &Submission) -> CheckOutcome {
        let passed = submission.elapsed_ms >= self.min_elapsed_ms
            && submission.elapsed_ms <= self.max_elapsed_ms;
        CheckOutcome {
            passed,
            reason: "submission timing looks non-human",
        }
    }
}

/// Runs every check in order, short-circuiting on the first failure.
pub fn run_all(
    checks: &[Box<dyn HumanCheck + Send + Sync>],
    session: &Session,
    submission: &Submission,
) -> Result<(), (&'static str, &'static str)> {
    for check in checks {
        let outcome = check.run(session, submission);
        if !outcome.passed {
            return Err((check.name(), outcome.reason));
        }
    }
    Ok(())
}
