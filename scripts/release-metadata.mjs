import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export const repository = "xLusyo/Launchpad";
export const archive = "Launchpad.app.tar.gz";
const stable = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;

export function validateVersion(version, packageVersion, releases) {
  if (!stable.test(version) || version !== packageVersion) {
    throw new Error(
      "Supply a stable version matching Cargo.toml, for example 1.1.0.",
    );
  }
  const requested = version.split(".").map(BigInt);
  for (const release of releases) {
    const previous = release.tag_name.replace(/^v/, "");
    if (version === previous) {
      throw new Error(
        "A draft or release already exists for this version. Inspect it before retrying.",
      );
    }
    if (release.draft || release.prerelease) continue;
    if (!stable.test(previous)) {
      throw new Error("Cannot compare the published version " + previous);
    }
    const parts = previous.split(".").map(BigInt);
    const index = parts.findIndex((part, i) => part !== requested[i]);
    if (requested[index] < parts[index]) {
      throw new Error("The new version must be higher than " + previous);
    }
  }
}

export function manifest(version, notes, signature) {
  if (!signature.trim()) throw new Error("Missing update signature.");
  const asset = {
    url: `https://github.com/${repository}/releases/download/v${version}/${archive}`,
    signature: signature.trim(),
  };
  return {
    version,
    notes,
    platforms: { "darwin-aarch64": asset, "darwin-x86_64": asset },
  };
}

export function writeManifest(directory, version, notes) {
  const signature = readFileSync(join(directory, archive + ".sig"), "utf8");
  const data = manifest(version, notes, signature);
  writeFileSync(
    join(directory, "latest.json"),
    JSON.stringify(data, null, 2) + "\n",
  );
}

if (import.meta.main) {
  const [, , directory, version, notes] = process.argv;
  validateVersion(version, version, []);
  writeManifest(directory, version, notes);
}
