//! Proof-of-Work challenge generation and verification.
//!
//! The idea: the client must find a `nonce` such that
//! sha256(challenge ++ nonce) starts with `difficulty` hex zero characters.
//! This is cheap for a single honest browser (a few hundred ms in a Web Worker)
//! but expensive to run at bot-farm scale across thousands of requests.

use rand::Rng;
use sha2::{Digest, Sha256};

/// A freshly generated PoW challenge, sent to the client.
#[derive(Debug, Clone)]
pub struct PowChallenge {
    pub challenge: String,
    pub difficulty: u8,
}

/// Generates a new random challenge string and assigns a difficulty.
///
/// Difficulty is intentionally low (3-4 hex chars) since this is a
/// for-fun project, not a production anti-bot system.
pub fn generate_challenge(difficulty: u8) -> PowChallenge {
    let mut rng = rand::thread_rng();
    let random_bytes: [u8; 16] = rng.gen();
    let challenge = hex::encode(random_bytes);
    PowChallenge {
        challenge,
        difficulty,
    }
}

/// Verifies that `nonce` solves `challenge` at the required `difficulty`.
pub fn verify_pow(challenge: &str, nonce: &str, difficulty: u8) -> bool {
    let mut hasher = Sha256::new();
    hasher.update(challenge.as_bytes());
    hasher.update(nonce.as_bytes());
    let digest = hasher.finalize();
    let hex_digest = hex::encode(digest);

    let required_prefix: String = std::iter::repeat('0').take(difficulty as usize).collect();
    hex_digest.starts_with(&required_prefix)
}

// Minimal local hex module to avoid pulling in an extra crate just for encoding.
mod hex {
    pub fn encode<T: AsRef<[u8]>>(data: T) -> String {
        data.as_ref()
            .iter()
            .map(|b| format!("{:02x}", b))
            .collect()
    }
}
