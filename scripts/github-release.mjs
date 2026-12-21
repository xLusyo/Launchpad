import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { archive, repository, validateVersion } from "./release-metadata.mjs";

function run(program, ...args) {
  return execFileSync(program, args, {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  }).trim();
}

export function preflight(version, commit, cli = run) {
  const metadata = JSON.parse(
    cli("cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"),
  );
  const pkg = metadata.packages.find((p) => p.name === "launchpad");
  validateVersion(version, pkg.version, []);
  const info = JSON.parse(cli("gh", "api", "repos/" + repository));
  if (info.private || !info.permissions?.push)
    throw new Error(
      "Sign in to GitHub with write access to the public Launchpad repository.",
    );
  const remote = cli(
    "gh",
    "api",
    "repos/" + repository + "/commits/" + commit,
    "--jq",
    ".sha",
  );
  if (remote !== commit)
    throw new Error("Push the release commit to GitHub first.");
  const pages = JSON.parse(
    cli(
      "gh",
      "api",
      "--paginate",
      "--slurp",
      "repos/" + repository + "/releases",
    ),
  );
  validateVersion(version, pkg.version, pages.flat());
  const tag = "refs/tags/v" + version;
  const refs = cli(
    "git",
    "ls-remote",
    "https://github.com/" + repository + ".git",
    tag,
    tag + "^{}",
  );
  if (refs && refs.split("\n").at(-1).split("\t")[0] !== commit) {
    throw new Error("The remote tag points at a different commit.");
  }
}

export function verifyDraft(draft, paths, commit) {
  if (
    !draft.isDraft ||
    draft.targetCommitish !== commit ||
    draft.assets.length !== paths.length
  ) {
    throw new Error("Unexpected GitHub draft, commit or file count.");
  }
  for (const [name, path] of paths) {
    const asset = draft.assets.find((a) => a.name === name);
    const digest =
      "sha256:" + createHash("sha256").update(readFileSync(path)).digest("hex");
    if (asset?.state !== "uploaded" || asset.digest !== digest) {
      throw new Error(
        "Check the draft before publishing. Could not verify " + name,
      );
    }
  }
}

export function createDraft(version, commit, directory, cli = run) {
  const metadata = JSON.parse(
    readFileSync(join(directory, "latest.json"), "utf8"),
  );
  if (metadata.version !== version)
    throw new Error("Staged version does not match the requested release.");
  const tag = "v" + version;
  const paths = ["Launchpad.dmg", archive, archive + ".sig", "latest.json"].map(
    (name) => [name, join(directory, name)],
  );
  const description =
    metadata.notes +
    "\n\nDownload Launchpad.dmg and copy Launchpad to Applications. This build is ad hoc signed. macOS may block the first launch.";
  cli(
    "gh",
    "release",
    "create",
    tag,
    "--repo",
    repository,
    "--draft",
    "--target",
    commit,
    "--title",
    "Launchpad " + version,
    "--notes",
    description,
    ...paths.map(([, path]) => path),
  );
  const draft = JSON.parse(
    cli(
      "gh",
      "release",
      "view",
      tag,
      "--repo",
      repository,
      "--json",
      "databaseId,isDraft,targetCommitish,url",
    ),
  );
  const { assets } = JSON.parse(
    cli("gh", "api", "repos/" + repository + "/releases/" + draft.databaseId),
  );
  verifyDraft({ ...draft, assets }, paths, commit);
  console.log(
    "Review the verified draft and click Publish release when ready.\n" +
      draft.url,
  );
}

if (import.meta.main) {
  const [, , action, version, commit, directory] = process.argv;
  try {
    if (action === "check") preflight(version, commit);
    else if (action === "draft") {
      createDraft(version, commit, directory);
    } else throw new Error("Unknown release action.");
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
