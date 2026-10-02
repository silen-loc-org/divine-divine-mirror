# AGENTS.md

Divine is a self-hosted inference gateway: a single Rust/Actix-web application
that authenticates callers with a bearer API key and transparently proxies
inference requests to one upstream service, streaming responses (including
server-sent events) straight back.

## Commands

- `mise run verify` — `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`. Run this before you finish.
- `mise run test` (or `cargo test <name>` for one test); `mise run fmt` formats; `mise run run` serves on `:9090`.

## Layout

`src/main.rs` builds the app and registers routes in `configure_app` plus the
unauthenticated `/up` and `/version` handlers. `src/config.rs` reads environment
configuration. `src/auth.rs` holds API-key generation and constant-time bearer
verification. `src/proxy.rs` owns the forwarding logic: `proxy` authenticates
and forwards, and `forward` streams the upstream response back.

## Rules

- Tests are `#[cfg(test)]` modules colocated in the file they cover; the HTTP
  integration tests live in `src/main.rs` and use `actix_web::test`.
- Clippy runs at `pedantic` with `-D warnings`. Prefer `?` over `.unwrap()`, and
  `log::error!`/`log::warn!` before returning an HTTP error.
- Never forward the caller's `Authorization` header upstream: Divine swaps in
  its own upstream key (`authorization`), when one is configured. Upstream
  headers are set with string names because Actix-web and reqwest link against
  different major versions of the `http` crate.

## Config and auth

Env vars are read in `src/config.rs`: `PORT` (8080, Docker 80), `API_KEY`
(generated and logged when unset), `CONNECT_TIMEOUT_SECS` (30), `INFERENCE_API`
(`https://opencode.ai/inference`), and `INFERENCE_API_KEY` for the upstream
bearer token. Inference requests must present
`Authorization: Bearer <API_KEY>`; `/up` and `/version` are public.
