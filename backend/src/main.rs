//! CakeGate backend.
//!
//! A small, honest, for-fun anti-bot gate: solve a proof-of-work puzzle,
//! don't touch the honeypot field, take a believable amount of time —
//! and you get a cake. Bots, in theory, don't.

mod checks;
mod pow;
mod session;

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Json},
    routing::{get, post},
    Router,
};
use checks::{run_all, HoneypotCheck, HumanCheck, ProofOfWorkCheck, Submission, TimingCheck};
use dashmap::DashMap;
use serde::Serialize;
use session::{new_store, Session, SessionStore};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tower_http::cors::CorsLayer;
use tower_http::services::ServeDir;
use uuid::Uuid;

const POW_DIFFICULTY: u8 = 4; // leading hex zeros required
const MIN_ELAPSED_MS: u64 = 800; // nobody bakes a cake in under 800ms
const MAX_ELAPSED_MS: u64 = 120_000; // give up after 2 minutes
const SESSION_TTL: Duration = Duration::from_secs(300);

#[derive(Clone)]
struct AppState {
    sessions: SessionStore,
    /// One-time cake tokens: token -> already claimed?
    cake_tokens: Arc<DashMap<String, bool>>,
    checks: Arc<Vec<Box<dyn HumanCheck + Send + Sync>>>,
}

#[derive(Serialize)]
struct ChallengeResponse {
    session_id: String,
    pow_challenge: String,
    pow_difficulty: u8,
    honeypot_field: String,
    min_elapsed_ms: u64,
}

async fn get_challenge(State(state): State<AppState>) -> impl IntoResponse {
    let pow = pow::generate_challenge(POW_DIFFICULTY);
    let session_id = Uuid::new_v4();
    // Randomize the honeypot field name so scrapers can't hardcode it.
    let honeypot_field_name = format!("field_{}", Uuid::new_v4().simple());

    state.sessions.insert(
        session_id,
        Session {
            pow_challenge: pow.challenge.clone(),
            pow_difficulty: pow.difficulty,
            honeypot_field_name: honeypot_field_name.clone(),
            created_at: Instant::now(),
            verified: false,
        },
    );

    Json(ChallengeResponse {
        session_id: session_id.to_string(),
        pow_challenge: pow.challenge,
        pow_difficulty: pow.difficulty,
        honeypot_field: honeypot_field_name,
        min_elapsed_ms: MIN_ELAPSED_MS,
    })
}

#[derive(Serialize)]
struct VerifyResponse {
    success: bool,
    cake_token: Option<String>,
    failed_check: Option<&'static str>,
}

async fn verify(
    State(state): State<AppState>,
    Json(submission): Json<Submission>,
) -> impl IntoResponse {
    let session_id = match Uuid::parse_str(&submission.session_id) {
        Ok(id) => id,
        Err(_) => return (StatusCode::BAD_REQUEST, Json(VerifyResponse {
            success: false,
            cake_token: None,
            failed_check: Some("invalid_session_id"),
        })),
    };

    let session = match state.sessions.get(&session_id) {
        Some(s) => s.clone(),
        None => {
            return (
                StatusCode::NOT_FOUND,
                Json(VerifyResponse {
                    success: false,
                    cake_token: None,
                    failed_check: Some("session_not_found_or_expired"),
                }),
            )
        }
    };

    match run_all(&state.checks, &session, &submission) {
        Ok(()) => {
            state.sessions.remove(&session_id);
            let token = Uuid::new_v4().to_string();
            state.cake_tokens.insert(token.clone(), false);
            (
                StatusCode::OK,
                Json(VerifyResponse {
                    success: true,
                    cake_token: Some(token),
                    failed_check: None,
                }),
            )
        }
        Err((check_name, _reason)) => (
            StatusCode::FORBIDDEN,
            Json(VerifyResponse {
                success: false,
                cake_token: None,
                failed_check: Some(check_name),
            }),
        ),
    }
}

#[derive(serde::Deserialize)]
struct CakeQuery {
    token: String,
}

#[derive(Serialize)]
struct CakeResponse {
    granted: bool,
    message: &'static str,
    cake_emoji: &'static str,
}

async fn get_cake(State(state): State<AppState>, Query(query): Query<CakeQuery>) -> impl IntoResponse {
    match state.cake_tokens.get_mut(&query.token) {
        Some(mut claimed) if !*claimed => {
            *claimed = true;
            (
                StatusCode::OK,
                Json(CakeResponse {
                    granted: true,
                    message: "The cake is not a lie. Enjoy.",
                    cake_emoji: "🎂",
                }),
            )
        }
        Some(_) => (
            StatusCode::GONE,
            Json(CakeResponse {
                granted: false,
                message: "This cake token was already claimed.",
                cake_emoji: "🍽️",
            }),
        ),
        None => (
            StatusCode::NOT_FOUND,
            Json(CakeResponse {
                granted: false,
                message: "Unknown cake token.",
                cake_emoji: "❓",
            }),
        ),
    }
}

async fn background_sweeper(sessions: SessionStore) {
    let mut interval = tokio::time::interval(Duration::from_secs(60));
    loop {
        interval.tick().await;
        session::sweep_expired(&sessions, SESSION_TTL);
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let checks: Vec<Box<dyn HumanCheck + Send + Sync>> = vec![
        Box::new(ProofOfWorkCheck),
        Box::new(HoneypotCheck),
        Box::new(TimingCheck {
            min_elapsed_ms: MIN_ELAPSED_MS,
            max_elapsed_ms: MAX_ELAPSED_MS,
        }),
    ];

    let sessions = new_store();
    let state = AppState {
        sessions: sessions.clone(),
        cake_tokens: Arc::new(DashMap::new()),
        checks: Arc::new(checks),
    };

    tokio::spawn(background_sweeper(sessions));

    let app = Router::new()
        .route("/api/challenge", get(get_challenge))
        .route("/api/verify", post(verify))
        .route("/api/cake", get(get_cake))
        .nest_service(
            "/",
            ServeDir::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../frontend")),
        )
        .layer(CorsLayer::permissive())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080")
        .await
        .expect("failed to bind port 8080");
    tracing::info!("CakeGate listening on http://0.0.0.0:8080");
    axum::serve(listener, app).await.expect("server error");
}
