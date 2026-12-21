# Launchpad

Launchpad is a local desktop workspace for managing projects, tasks, contacts, and reminders. It stores your workspace in SQLite on your computer. It runs without an account or a separate database server.

## Features

- Organize projects into spaces, folders, and lists. Manage tasks in list, board, and calendar views, or find them across projects with My Work, search, and saved filters.
- Set up custom workflows, recurring tasks, dependencies, checklists, templates, and time tracking.
- Manage companies and contacts in the CRM. Link them to projects and tasks, attach files to tasks, and import or export contacts as CSV.
- Set task reminders, receive Inbox alerts, and automate routine changes such as tagging tasks. Export dated tasks as an `.ics` calendar.
- Personalize Home with your display name and time zone. Create and restore local backups from Settings.

## macOS releases

Download the DMG from [GitHub Releases](https://github.com/xLusyo/Launchpad/releases) when a release is available. Copy Launchpad to Applications before opening it. This free build uses ad hoc signing, so macOS may require approval. It supports Intel and Apple silicon Macs running macOS 14.5 or later.

Launchpad checks for updates at startup and from **Settings → Software updates**. Use **Review update** to see the release notes, save your work and choose **Update and Restart**. **Later** keeps the current version running. You can check again in Settings.

The public build starts with an empty workspace. Its data and backups stay separate from development and persist across updates. [Prepare a signed release and review the GitHub draft](docs/releases.md).

## Google Calendar

Google sign-in and sync are disabled in the public build. Local task dates and iCalendar export still work.

In development, the optional [Google Calendar integration](docs/google-calendar.md) adds two-way event sync, offline editing, meeting invitations, deadline sync and linked work sessions. Use **Integrations** to connect one account and select calendars. A Google desktop OAuth client is required for sign-in. The local Calendar works without Google.

## Run from source

Install Node.js 24 with npm, a current stable Rust toolchain, and the native dependencies for your operating system. [Tauri desktop prerequisites](https://v2.tauri.app/start/prerequisites/)

From the repository root, install the frontend dependencies and start the desktop app.

```sh
npm ci --prefix frontend
npm --prefix frontend run desktop
```

The desktop command starts Vite on port `5173` and opens Launchpad with its local database and native dialogs available.

## Build and test

Run these commands from the repository root after installing dependencies. The Rust checks use `rustfmt` and Clippy.

```sh
npm --prefix frontend test
npm --prefix frontend run build
cargo fmt --check
cargo clippy --locked --all-targets
cargo test --locked
```

For an optimized development executable, build the frontend first and run the following command. The binary in `target/release/` uses development storage. Use the [release command](docs/releases.md) for distribution.

```sh
cargo build --release --locked --features tauri/custom-protocol
```

## Local data and backups

Launchpad creates its database in the system’s application data directory and applies migrations at startup. For development, set `DATABASE_URL` in the process environment to use a separate SQLite database. The `compose.yaml` file supplies this variable for the repository’s Rust container.

Use **Settings → Database backups** to create and restore snapshots. Snapshots include task attachments and saved calendar data, including guest addresses and pending changes. Google credentials are excluded. Launchpad creates a recovery snapshot before a compatible restore.

## Project structure

- [`frontend/`](frontend/) contains the Vue and TypeScript interface, built with Vite.
- [`src/`](src/) contains the Rust and Tauri backend for projects, CRM, notifications, and storage.
- [`migrations/`](migrations/) contains the SQLx migrations for SQLite.
- [`docs/project-tasks.md`](docs/project-tasks.md) describes the data model and how features use it.

## Roadmap
- Email within the app by connected email platform (GMail first)
- Integration with other Project Management tool to pull your task

## Contributing

For a bug report, include your operating system, the steps to reproduce the issue, and what happened compared with what you expected. Keep pull requests focused and list the checks you ran. When changing data storage, include a migration and check backup and restore behavior.

## License

An open-source license is pending.
