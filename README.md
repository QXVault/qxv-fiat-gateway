# qxv-fiat-gateway

Fiat gateway for **QXV — Quantum X Vault**: NFC payments, on/off-ramp via partner networks.

> Stage 0: axum service with validated stubs + idempotency. Stage 2: partner integrations (MoonPay / Transak / Ramp / Wirex / Solaris / Marqeta), PostgreSQL, ML-fraud, on-chain escrow calls.

## Status

🟡 **Stage 0 (Foundation).** Validated endpoints + in-memory idempotency. Real partner integrations, PostgreSQL persistence, ML-fraud, Chainlink rate oracle — Stage 2+.

## Endpoints

| Method | Path | Purpose | Status |
|--------|------|---------|--------|
| GET | `/health` | Service health | ✅ |
| POST | `/nfc/webhook` | NFC authorization webhook (from BIN sponsor) | ✅ validated stub |
| POST | `/onramp/session` | Create on-ramp session | ✅ validated stub |
| POST | `/offramp` | Create off-ramp request | ✅ validated stub |

## NFC webhook

Receives authorization from BIN sponsor (Wirex / Solaris / Marqeta) on every contactless payment.

**Request:**

~~~json
{
  "transaction_id": "tx-1",
  "card_token": "ct-abc",
  "merchant": "Magnit",
  "amount_fiat": "12.50",
  "currency": "USD",
  "timestamp": 1700000000,
  "signature": "0xdead"
}
~~~

**Response (approved):**

~~~json
{
  "status": "approved",
  "reason": null,
  "tx_hash": "0x..."
}
~~~

**Validation (Stage 0):**

- `amount_fiat` must be positive decimal
- `currency` must be one of USD, EUR, RUB, KZT, AED, GBP
- `transaction_id` is idempotent (duplicate returns "already_processed")
- `tx_hash` is deterministic: `sha3_256("nfc:{transaction_id}:{amount_fiat}")`

**Stage 2 pipeline (full):**

1. Verify HMAC signature from partner
2. Idempotency check (`transaction_id`)
3. Card token -> user lookup
4. KYC level >= 2 (Sumsub)
5. Daily/monthly limits
6. Rate oracle (Chainlink / Pyth)
7. Fraud ML score (<0.4 approve, 0.4-0.7 3DS, >0.7 decline)
8. QXV balance check
9. Spend QXV (on-chain or custodial)
10. `record_fiat_tx` on-chain
11. Respond to partner (< 2 sec)

## On-ramp

**Request:**

~~~json
{
  "amount_fiat": "100.00",
  "currency": "USD"
}
~~~

**Response:**

~~~json
{
  "session_id": "0x...",
  "partner_url": "https://partner.example.com/onramp?session=0x...",
  "status": "pending"
}
~~~

**Stage 2:** create actual session with MoonPay / Transak / Ramp, return real `partner_url`.

## Off-ramp

**Request:**

~~~json
{
  "partner": "moonpay",
  "qxv_amount": "1000000000000000000",
  "currency": "USD",
  "destination_type": "card",
  "destination_token": "tok-1"
}
~~~

**Response:**

~~~json
{
  "request_id": "0x...",
  "status": "pending",
  "reason": null
}
~~~

**Validation:**

- `qxv_amount` must be positive integer (u128 decimal string)
- `destination_type` must be `card` or `bank_account`

**Stage 2:** call `OfframpEscrow.create()` on-chain, call partner off-ramp API, listen for `payout.completed` / `payout.failed` webhooks -> `escrow.complete()` / `escrow.refund()`.

## Quick start

~~~bash
# Build
cargo build

# Run (default bind 0.0.0.0:8083)
BIND_ADDR=0.0.0.0:8083 cargo run

# Test (14 tests)
cargo test
~~~

## Tests

**14 tests passed:**

- `health_returns_ok` — `/health` returns ok + version
- `nfc_webhook_valid_approved` — valid NFC request -> approved + tx_hash
- `nfc_webhook_invalid_amount_declined` — negative amount -> declined (`invalid_amount`)
- `nfc_webhook_non_numeric_amount_declined` — non-numeric -> declined
- `nfc_webhook_unsupported_currency_declined` — unknown currency -> declined (`unsupported_currency`)
- `nfc_webhook_idempotent_on_duplicate_transaction_id` — duplicate tx_id -> approved with `already_processed`
- `nfc_webhook_missing_field_422` — missing fields -> 422 (serde validation)
- `onramp_session_valid` — valid request -> pending + partner_url
- `onramp_session_invalid_amount` — invalid amount -> status `invalid`
- `offramp_valid_card` — valid card off-ramp -> pending + request_id
- `offramp_valid_bank_account` — valid bank account off-ramp -> pending
- `offramp_invalid_qxv_amount` — 0 -> failed (`invalid_qxv_amount`)
- `offramp_invalid_qxv_amount_non_numeric` — "not-a-number" -> failed
- `offramp_invalid_destination_type` — "crypto_wallet" -> failed (`invalid_destination_type`)

## Architecture

See [qxv-docs/docs/26-fiat.md](https://github.com/QXVault/qxv-docs/blob/main/docs/26-fiat.md).

**Partner model:** QXV is the technical layer (gateway, conversion, risk-scoring, UX). Partner is the licensed layer (KYC/AML, cards, banking rails).

| Product | Partners |
|---------|----------|
| NFC payment | Wirex / Solaris / Marqeta / Railsr |
| On-ramp | MoonPay / Transak / Ramp / Banxa |
| Off-ramp | MoonPay / Transak / Ramp / Wirex |
| KYC | Sumsub / Onfido |
| AML | Chainalysis KYT |
| Rates | Chainlink / Pyth |

## Related contracts

- [`qxv-contracts/OfframpEscrow.sol`](https://github.com/QXVault/qxv-contracts/blob/main/src/OfframpEscrow.sol) — on-chain escrow for off-ramp (complete/refund)
- [`qxv-contracts/QC20.sol`](https://github.com/QXVault/qxv-contracts/blob/main/src/QC20.sol) — escrow whitelist (escrowTransfer)

## Docs

- Master document: [qxv-docs](https://github.com/QXVault/qxv-docs)
- Fiat spec: [qxv-docs/docs/26-fiat.md](https://github.com/QXVault/qxv-docs/blob/main/docs/26-fiat.md)
- Fiat schemas: [qxv-docs/specs/fiat/](https://github.com/QXVault/qxv-docs/tree/main/specs/fiat)
- SDK fiat module: [qxv-sdk/src/fiat/](https://github.com/QXVault/qxv-sdk/tree/main/src/fiat)

## License

MIT (to be added at testnet stage).
