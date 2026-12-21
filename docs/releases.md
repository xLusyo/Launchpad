# Publish Launchpad for macOS

A release starts on your Mac. The release command builds and tests a universal app, signs the update and uploads a **draft** to [xLusyo/Launchpad](https://github.com/xLusyo/Launchpad/releases). You decide when to publish. Once published, GitHub serves the installer and updates even when your Mac is offline.

## Prepare the release Mac once

Use the Xcode command line tools, Node.js 24.2 or later, npm, GitHub CLI, and a stable Rust toolchain with Clippy, rustfmt and both Mac targets. If you installed rustup through Homebrew, put its executable directory first for this terminal session.

```sh
export PATH="$(brew --prefix rustup)/bin:$PATH"
rustup target add aarch64-apple-darwin x86_64-apple-darwin
rustup component add rustfmt clippy
gh auth login --hostname github.com
```

Use an account with write access. Run the remaining commands at the repository root. Make sure you have no existing Launchpad signing key before generating one.

```sh
npm ci --prefix frontend
mkdir -p "$HOME/.tauri"
./frontend/node_modules/.bin/tauri signer generate -w "$HOME/.tauri/launchpad.key"
cp "$HOME/.tauri/launchpad.key.pub" release.pub
```

Choose a strong password at the prompt. Back up the private key and password securely. Commit only the public key file `release.pub`. Keep it stable across versions. Existing installations will reject packages signed by a different key. If you lose the private key, users may need to install a new DMG manually.

The [Tauri updater signature](https://v2.tauri.app/plugin/updater/#signing-updates) authenticates the package and version. The app itself uses [ad hoc macOS signing](https://v2.tauri.app/distribute/sign/macos/). Apple has not notarized it. [Gatekeeper](https://support.apple.com/en-us/102445) may require approval or block the app on managed Macs. Never ask users to disable system security.

## Prepare each release

1. Set a higher stable version in `Cargo.toml` and run `cargo check` to refresh `Cargo.lock`. The first release can use the existing version. Commit and push the reviewed source and lockfile. The latest commit subject supplies the short release notes in the app and on GitHub.
2. Start with a clean checkout. Replace the example version with the one in `Cargo.toml`. Enter your signing password when prompted.

```sh
./scripts/release.sh 0.1.0
```

The script checks the remote commit, version, existing releases and tag. It builds a clean copy of the pushed files, runs the frontend, Rust and release tests, and stages four files under `target/production/releases/`. It verifies the signed archive for both architectures and uses Tauri to install it into a disposable app bundle. It compares the uploaded file digests against the local files and prints the draft link.

| File | Purpose |
| --- | --- |
| `Launchpad.dmg` | First installation. Copy Launchpad into Applications before opening it. |
| `Launchpad.app.tar.gz` | Signed universal update package. |
| `Launchpad.app.tar.gz.sig` | Signature for this exact archive and version. |
| `latest.json` | Version, notes and matching archive URL and signature for both architectures. |

Use the default key location or set `TAURI_SIGNING_PRIVATE_KEY` to an absolute path outside the repository. An environment supplied by a secret manager may set `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Keep both values out of the repository and logs. Use a clean shell without development settings.

## Review before publishing

- Check the draft tag, exact commit, notes and four files. Keep the asset names unchanged. Inspect the archive and DMG for unwanted files. Only the public updater key belongs in the app.
- Test first launch on a clean Mac. Verify local task dates, export, preferences, attachments and backups. Confirm there is no Google sign-in or synchronization. Development keeps `local.lusyo.allinone`. Production uses `com.xlusyo.launchpad`, ignores `DATABASE_URL` and runs the same migrations on its own database. Do not copy or delete a development workspace.
- Test on Intel and Apple silicon. The configuration uses macOS 14.5 as a conservative minimum for the [WebKit color functions](https://webkit.org/blog/15383/webkit-features-in-safari-17-5/) used by the UI. Record which OS versions you actually tested.
- A draft cannot be fetched through the public update URL. To rehearse before publishing, use an isolated macOS account or VM. Build an older test version with the same identifier and public key. Override only its feed at build time to a trusted HTTPS test server. Mirror the GitHub paths below and change the archive URLs in a copy of the manifest. Serve the unchanged signed archive. Never distribute this test build or disable certificate verification.
- Check that **Later** defers installation, **Check for Updates** works, and **Update and Restart** reopens the newer version with its data intact. Try an offline check, interrupted download, modified archive, mismatched version and cancelled system prompt. Check that backup or restore blocks installation.

## Publish and verify

Click **Publish release** on the reviewed draft and mark it as the latest stable release. The public check reads [latest.json](https://github.com/xLusyo/Launchpad/releases/latest/download/latest.json). Both platform entries point at the same archive under `/xLusyo/Launchpad/releases/download/v<VERSION>/Launchpad.app.tar.gz`.

Check the DMG and feed without a GitHub login. Confirm a current installation reports that it is up to date. From the second release onward, update a previous public installation and check its version and workspace after restart.

## Recovery

A failed build stops before upload. A failed upload or digest check can leave an incomplete draft. Inspect the existing draft before retrying. A duplicate version or mismatched tag stops the command. Keep incomplete drafts unpublished.

If an update is faulty, restore the last good release as latest and ship a higher corrected version. Installed apps reject downgrades. Keep a compatible backup before testing migration changes. An older executable may be unable to open a newer database.
