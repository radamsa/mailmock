.PHONY: build run check test fmt clippy clean

## Build the release binary
build:
	cargo build --release

## Run the app (accepts extra args, e.g. `make run ARGS="start --config config/mailmock.example.toml"`)
run:
	cargo run -- $(ARGS)

## Full verification: fmt + clippy + tests
check: fmt clippy test

## Format check
fmt:
	cargo fmt --check

## Lint (warnings as errors)
clippy:
	cargo clippy --workspace --all-targets --all-features -- -D warnings

## Run all workspace tests
test:
	cargo test --workspace

## Remove build artifacts
clean:
	cargo clean
