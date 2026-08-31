# AGENTS.md

Pre-code Rust project. All design context lives in `docs/`.

## Build & verify

```bash
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

All three must pass before any commit. Use `cargo test --release --workspace` for release validation.

## Architecture

Single Rust workspace (`crates/`), filesystem-only storage, no databases ever.

Dependency direction — protocol crates depend on `mailcore`, never the reverse:

```
smtp/imap/pop3/caldav → mailcore → storage
```

```
mailcore/storage/auth → storage/protocol crates
```

- `mailcore`: domain model, traits, application services, events
- `storage`: filesystem implementation behind traits
- `auth`: authentication (PLAIN/LOGIN MVP, extensible to SCRAM-SHA-256)
- `protocol`: shared parser primitives (line reader, literal reader, sequence sets)
- `smtp/imap/pop3`: isolated protocol state machines
- `webdav`: WebDAV/HTTP layer
- `caldav`: CalDAV semantics (depends on webdav)
- `debug-api`: HTTP debug/inspection endpoints
- `testkit`: protocol test clients for integration tests
- `mailmock`: executable entry point

> **Naming gotcha:** the domain crate is `mailcore`, NOT `core`. A crate named
> `core` shadows the Rust standard library's `core`, breaking `thiserror`
> derive macros (they emit `::core::...` paths). Don't rename it back.

## Hard rules

1. **No database.** Persistent state = filesystem only (`.toml`, `.json`, `.eml`, `.ics`).
2. **No direct filesystem access from protocol crates.** All mutations go through Core services → Storage traits.
3. **No imports of `smtp`/`imap`/`pop3`/`caldav` in `mailcore`.** Mailcore must not know about protocols.
4. **No hidden persistent state.** All derived data must be rebuildable from primary files.
5. **Atomic commit for every persistent write:** temp → fsync → rename. Never write directly to final path.
6. **Events published only after successful commit.** Write → commit → event (never event → write).
7. **Capability advertisement tied to real implementation.** Never advertise in `CAPABILITY`/`EHLO`/`CAPA` what isn't fully working.
8. **Protocol errors must not panic.**
9. **Client-supplied input must never produce filesystem paths without sanitization.** Use `StoragePathResolver` for all path construction.
10. **Protocols never generate UID/ETag/ModSeq themselves.** Storage/Core owns these.
11. **`.eml` is immutable after commit.**
12. **UTF-8 throughout.** No ASCII-only assumptions on mailbox names, addresses, subjects, headers, or calendar names.

## IMAP parser

Do NOT use `split_whitespace()`. IMAP requires a proper lexer for atoms, quoted strings, literals (`{123}`, `{123+}`), parenthesized lists, sequence sets, and NIL.

## Storage layout

```
data/domains/{domain}/users/{user}/
  user.toml
  mail/{mailbox}/mailbox.toml, messages/*.eml, metadata/*.json, changes/*.json
  calendars/{calendar}/collection.toml, *.ics, changes/*.json
```

`mailbox.toml`: `uid_validity`, `next_uid`, `highest_modseq`.
Each `.eml` has a corresponding `metadata/{uid}.json` with uid/modseq/flags/date/size.

## RFC baseline

- IMAP: RFC 9051 (rev2), RFC 7162 (CONDSTORE/QRESYNC), RFC 4315 (UIDPLUS)
- SMTP: RFC 5321, RFC 6409 (submission), RFC 4954 (AUTH), RFC 3461 (DSN), RFC 6531 (SMTPUTF8)
- POP3: RFC 1939, RFC 5034 (AUTH)
- CalDAV: RFC 4791, RFC 4918 (WebDAV), RFC 5545 (iCalendar), RFC 6578 (sync), RFC 6638 (scheduling)
- TLS: TLS 1.2+, prefer implicit TLS for access/submission (RFC 8314)

## Reference docs

- `docs/mvp.md` — technical spec with all 50 implementation phases
- `docs/MVP_IMPLEMENTATION_PLAN.md` — step-by-step build plan, coding-agent task sequence, and critical rules
- `docs/roadmap.md` — architectural rationale and filesystem model
