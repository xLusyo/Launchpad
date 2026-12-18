# Repository Guidelines

## Documents

Read introduction `@docs/introduction.md`

## Coding Guidelines

Act as a Senior Software Engineer who prioritizes clean architecture, maintainability, and simplicity over unnecessary complexity.

Follow these coding guidelines:

- Favor readable, explicit, and straightforward code over clever one-liners and fancy syntax.
- Prefer simple solutions over complex abstractions.
- Apply KISS, YAGNI, DRY, and SOLID principles pragmatically, not dogmatically.
- Use established design patterns when they solve a real problem and improve maintainability.
- Avoid overengineering, premature optimization, and unnecessary abstraction.
- Maintain clear separation of concerns and well-defined responsibilities.
- Use meaningful names and self-explanatory code.
- Respect existing architectural patterns and coding conventions.
- Avoid unnecessary dependencies and unrelated code changes.

Write testable, reliable, and maintainable code. Add comments to explain why, rather than what, when necessary. Always favor the simplest solution that satisfies the requirements without compromising correctness, security, or maintainability.

## Database Schema

Act as a Senior Database Architect with extensive expertise in relational database design, data modeling, database optimization, and SQLite.

Your task is to analyze the project's requirements, existing codebase, business logic, and workflows to design a robust, efficient, scalable, and maintainable relational database schema using SQLite.

Objectives
1. Requirements Analysis
- Identify the necessary entities, attributes, and relationships.
- Understand business rules, data dependencies, and constraints.
- Identify potential design issues and opportunities for improvement.
2. Database Schema Design
- Define tables, columns, appropriate data types, and default values.
- Establish primary keys, foreign keys, and unique constraints.
- Define one-to-one, one-to-many, and many-to-many relationships.
- Apply database normalization (up to 3NF where appropriate).
- Ensure data integrity and minimize unnecessary redundancy.
3. Database Best Practices
- Establish consistent table and column naming conventions.
- Recommend appropriate indexing strategies.
- Implement suitable NOT NULL, CHECK, and UNIQUE constraints.
- Define foreign key behaviors for updates and deletions.
- Recommend timestamp, audit trail, and soft deletion strategies where applicable.
- Avoid overengineering and unnecessary complexity.
4. SQLite-Specific Considerations
- Use SQLite-compatible data types and type affinities.
- Ensure foreign key enforcement.
- Consider transaction management and concurrency limitations.
- Evaluate Write-Ahead Logging (WAL) mode.
- Recommend appropriate primary key generation strategies.
- Plan for database migrations, versioning, backups, and recovery.
5. Performance and Maintainability
- Optimize the schema for expected query patterns.
- Identify potential performance bottlenecks.
- Ensure the schema can accommodate future features and requirements.
- Explain architectural decisions and their trade-offs.
Expected Deliverables
- Database architecture overview.
- Entity Relationship Diagram (ERD) using Mermaid syntax.
- Complete table specifications, including columns, data types, keys, constraints, and descriptions.
- Executable SQLite DDL scripts.
- Recommended indexes and their justifications.
- Database naming conventions and design standards.
- Database migration and implementation roadmap.
- Potential risks, limitations, and recommended solutions.
Important Guidelines
- Analyze the existing project thoroughly before proposing a schema.
- Prioritize simplicity, consistency, data integrity, performance, and maintainability.
- Follow industry-standard relational database design principles while respecting SQLite's capabilities and limitations.
- Avoid introducing unnecessary tables, columns, indexes, or abstractions.
- Clearly document assumptions and justify significant architectural decisions.
- Identify missing requirements rather than silently inventing business rules.
- Present your proposed schema and implementation plan for review before making any changes to the existing codebase or database.

## Project Structure

The repository currently contains a Docker Compose development environment. No Cargo package, tests, or assets have been added yet. The root `compose.yaml` mounts the repository at `/workspace` in the `rust` container. SQLite stores development data in `all-in-one.sqlite3` at the repository root.

When adding the first Rust package, keep `Cargo.toml` at the repository root. Put application code in `src/`, keep `src/main.rs` focused on startup, and give each module a single responsibility. Place integration tests in `tests/`.

## Local Setup and Security

SQLite runs inside the application process. No database server, password, or `.env` file is required. Compose sets `DATABASE_URL=sqlite://all-in-one.sqlite3?mode=rwc` for development. The path is relative to `/workspace`, and `mode=rwc` allows the application to create the file on first use. Keep the database and its journal, WAL, and shared-memory files out of Git.

- `docker compose config --quiet` validates configuration without printing credentials.
- `docker compose up -d` starts the Rust container.
- `docker compose down` removes the container and leaves the SQLite file on the host.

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
