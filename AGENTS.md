# Repository Guidelines

## Project Structure

The repository currently contains a Docker Compose development environment. No Cargo package, tests, or assets have been added yet. The root `compose.yaml` mounts the repository at `/workspace` in the `rust` container. PostgreSQL 17 stores its data in the `postgres_data` volume.

When adding the first Rust package, keep `Cargo.toml` at the repository root. Put application code in `src/`, keep `src/main.rs` focused on startup, and give each module a single responsibility. Place integration tests in `tests/`.

## Local Setup and Security

On a fresh checkout, create a local `.env` with `POSTGRES_PASSWORD` set to a random value from `openssl rand -hex 32`. Keep this file out of Git. Compose supplies `DATABASE_URL` to Rust. Use `postgres:5432` inside the Compose network.

- `docker compose config --quiet` validates configuration without printing credentials.
- `docker compose up -d` starts PostgreSQL and waits for it to become healthy before starting the Rust container.
- `docker compose down` stops the services and preserves database data. Adding `-v` deletes the volume.

## Build and Run

Open a shell with `docker compose exec rust bash`. Run the following commands from `/workspace`.

- `cargo init --name all-in-one --vcs none` creates the initial package. Run it only if `Cargo.toml` is absent.
- `cargo check` checks compilation during development.
- `cargo build` builds the debug binary.
- `cargo run` builds and runs the application.

## Coding Style and Testing

Use four-space indentation, `snake_case` for functions and modules, and `UpperCamelCase` for types. Before submitting Rust changes, run `cargo fmt --check`, `cargo clippy --all-targets`, and `cargo test`.

Use Rust’s built-in test harness. Keep unit tests beside the code in a `#[cfg(test)]` module. Name tests after observable behavior, such as `rejects_empty_username`. Cover invalid inputs and add regression tests for bug fixes. No coverage threshold is configured.

## Commits and Pull Requests

The only commit, `init docker compose`, uses a short lowercase subject. Follow that style and keep each commit focused. In pull requests, explain the change, link relevant issues, list checks run, and flag any configuration or database changes.
