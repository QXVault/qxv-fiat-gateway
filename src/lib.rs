//! QXV fiat gateway library.
//!
//! Endpoints (Stage 0: stubs with validation):
//! - GET  /health               — service status
//! - POST /nfc/webhook          — NFC authorization webhook (from BIN sponsor)
//! - POST /onramp/session       — create on-ramp session (MoonPay / Transak / Ramp)
//! - POST /offramp              — create off-ramp request (MoonPay / Transak / Wirex)
//!
//! Stage 0: validation + idempotency check + stub responses.
//! Stage 2: partner integrations, PostgreSQL, ML-fraud, on-chain escrow calls.

use axum::{
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sha3::{Digest, Sha3_256};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

/// Shared application state (Stage 0: in-memory idempotency store).
#[derive(Clone, Default)]
pub struct AppState {
    pub processed_nfc: Arc<Mutex<HashSet<String>>>,
    pub processed_onramp: Arc<Mutex<HashSet<String>>>,
}

/// Build the Axum router with shared state.
pub fn app() -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/nfc/webhook", post(nfc_webhook))
        .route("/onramp/session", post(onramp_session))
        .route("/offramp", post(offramp_request))
        .with_state(AppState::default())
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
    })
}

// ---------- NFC webhook ----------

#[allow(dead_code)]
#[derive(Deserialize)]
struct NfcAuthRequest {
    transaction_id: String,
    card_token: String,
    merchant: String,
    amount_fiat: String,
    currency: String,
    timestamp: i64,
    signature: String,
}

#[derive(Serialize)]
struct NfcAuthResponse {
    status: &'static str,
    reason: Option<String>,
    tx_hash: Option<String>,
}

async fn nfc_webhook(
    axum::extract::State(state): axum::extract::State<AppState>,
    Json(req): Json<NfcAuthRequest>,
) -> Json<NfcAuthResponse> {
    // Stage 0: validate required fields, idempotency check, stub approval.
    // Stage 2: verify HMAC signature, KYC check, limits, rate oracle, fraud ML, spend QXV.

    // Idempotency
    {
        let mut processed = state.processed_nfc.lock().unwrap();
        if processed.contains(&req.transaction_id) {
            return Json(NfcAuthResponse {
                status: "approved",
                reason: Some("already_processed".to_string()),
                tx_hash: None,
            });
        }
        processed.insert(req.transaction_id.clone());
    }

    // Validate amount is positive decimal
    let amount_ok = req
        .amount_fiat
        .parse::<f64>()
        .map(|v| v > 0.0)
        .unwrap_or(false);
    if !amount_ok {
        return Json(NfcAuthResponse {
            status: "declined",
            reason: Some("invalid_amount".to_string()),
            tx_hash: None,
        });
    }

    // Validate currency
    const SUPPORTED_CURRENCIES: [&str; 6] = ["USD", "EUR", "RUB", "KZT", "AED", "GBP"];
    if !SUPPORTED_CURRENCIES.contains(&req.currency.as_str()) {
        return Json(NfcAuthResponse {
            status: "declined",
            reason: Some("unsupported_currency".to_string()),
            tx_hash: None,
        });
    }

    // Stub: approved
    let tx_hash = sha3_256_hex(&format!("nfc:{}:{}", req.transaction_id, req.amount_fiat));
    Json(NfcAuthResponse {
        status: "approved",
        reason: None,
        tx_hash: Some(tx_hash),
    })
}

// ---------- On-ramp ----------

#[derive(Deserialize)]
struct OnrampRequest {
    amount_fiat: String,
    currency: String,
}

#[derive(Serialize)]
struct OnrampResponse {
    session_id: String,
    partner_url: String,
    status: &'static str,
}

async fn onramp_session(
    axum::extract::State(state): axum::extract::State<AppState>,
    Json(req): Json<OnrampRequest>,
) -> Json<OnrampResponse> {
    let amount_ok = req
        .amount_fiat
        .parse::<f64>()
        .map(|v| v > 0.0)
        .unwrap_or(false);
    let session_id = sha3_256_hex(&format!("onramp:{}:{}", req.amount_fiat, req.currency));

    {
        let mut processed = state.processed_onramp.lock().unwrap();
        processed.insert(session_id.clone());
    }

    let partner_url = if amount_ok {
        format!("https://partner.example.com/onramp?session={}", session_id)
    } else {
        String::new()
    };

    Json(OnrampResponse {
        session_id,
        partner_url,
        status: if amount_ok { "pending" } else { "invalid" },
    })
}

// ---------- Off-ramp ----------

#[allow(dead_code)]
#[derive(Deserialize)]
struct OfframpRequest {
    partner: String,
    qxv_amount: String,
    currency: String,
    destination_type: String,
    destination_token: String,
}

#[derive(Serialize)]
struct OfframpResponse {
    request_id: String,
    status: &'static str,
    reason: Option<String>,
}

async fn offramp_request(Json(req): Json<OfframpRequest>) -> Json<OfframpResponse> {
    // Validate
    let amount_ok = req
        .qxv_amount
        .parse::<u128>()
        .map(|v| v > 0)
        .unwrap_or(false);
    if !amount_ok {
        return Json(OfframpResponse {
            request_id: String::new(),
            status: "failed",
            reason: Some("invalid_qxv_amount".to_string()),
        });
    }
    if req.destination_type != "card" && req.destination_type != "bank_account" {
        return Json(OfframpResponse {
            request_id: String::new(),
            status: "failed",
            reason: Some("invalid_destination_type".to_string()),
        });
    }

    let request_id = sha3_256_hex(&format!(
        "offramp:{}:{}:{}",
        req.partner, req.qxv_amount, req.destination_token
    ));
    Json(OfframpResponse {
        request_id,
        status: "pending",
        reason: None,
    })
}

fn sha3_256_hex(input: &str) -> String {
    let mut hasher = Sha3_256::new();
    hasher.update(input.as_bytes());
    format!("0x{}", hex::encode(hasher.finalize()))
}
