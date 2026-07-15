# CakeGate 🎂

A cake for humans only — a small, honest, for-fun human-verification gate.

Solve a lightweight in-browser proof-of-work puzzle, don't touch the
invisible honeypot field, and take a believable amount of time doing it.
Pass all three, and the gate hands you a (metaphorical) cake.

This is **not** a production anti-bot product. It's a playful demo of
how a verification gate can feel like a small game instead of an
annoying CAPTCHA, built around a clean, pluggable check architecture.

## How it works

1. The browser requests a challenge from `/api/challenge`: a random
   string, a proof-of-work difficulty, and the name of a hidden honeypot
   input field (randomized per session so it can't be hardcoded).
2. The browser mines a `nonce` in a loop using `SubtleCrypto.digest`
   until `sha256(challenge + nonce)` starts with enough zero hex
   characters. A baking animation fills up while this happens.
3. The browser submits the nonce, the (empty) honeypot value, and the
   elapsed time to `/api/verify`.
4. The backend runs a small pipeline of checks — proof-of-work,
   honeypot, timing — each implementing a shared `HumanCheck` trait.
   Pass all of them, get a one-time cake token.
5. `/api/cake?token=...` redeems the token exactly once.

## Architecture

```
cakegate/
├── backend/            Rust (axum) API server
│   └── src/
│       ├── main.rs     Routes, app state, wiring
│       ├── pow.rs       Proof-of-work generation/verification
│       ├── checks.rs   HumanCheck trait + pluggable checks
│       └── session.rs  In-memory session store
└── frontend/            Static site + widget (no build step)
    ├── index.html
    ├── widget.js        Mining loop, animation, i18n
    ├── style.css
    └── locales/          en.json, ru.json
```

Verification logic is intentionally polymorphic: adding a new check
(TLS fingerprinting, mouse-entropy scoring, whatever) means writing a
new `HumanCheck` impl and adding it to the `checks` vector in
`main.rs` — nothing else changes.

## Running locally

```bash
cd backend
cargo run
```

Then open `http://localhost:8080` in a browser. The Rust server also
serves the static frontend directly, so there's no separate dev server
to run.

## Adding a language

Drop a new `frontend/locales/<lang>.json` file with the same keys as
`en.json`, then add an `<option>` to the language `<select>` in
`index.html`.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
