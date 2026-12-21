import test from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createHash } from "node:crypto";
import {
  archive,
  manifest,
  validateVersion,
  writeManifest,
} from "./release-metadata.mjs";
import { createDraft, preflight, verifyDraft } from "./github-release.mjs";

test("both Mac architectures share one versioned signed archive", () => {
  const data = manifest("1.2.3", "New features", "signature\n");
  assert.equal(
    data.platforms["darwin-x86_64"],
    data.platforms["darwin-aarch64"],
  );
  assert.deepEqual(data.platforms["darwin-aarch64"], {
    url: "https://github.com/xLusyo/Launchpad/releases/download/v1.2.3/Launchpad.app.tar.gz",
    signature: "signature",
  });
  assert.throws(() => manifest("1.2.3", "", " "));
});

test("only higher stable versions matching Cargo are accepted", () => {
  for (const value of [
    "1",
    "1.0",
    "01.0.0",
    "v1.1.0",
    "1.0.0-rc.1",
    "../1.0.0",
  ]) {
    assert.throws(() => validateVersion(value, value, []));
  }
  assert.throws(() => validateVersion("1.0.0", "1.0.1", []));
  assert.throws(() =>
    validateVersion("1.0.0", "1.0.0", [{ tag_name: "v1.0.0", draft: true }]),
  );
  const releases = [{ tag_name: "v1.9.0" }];
  assert.throws(() => validateVersion("1.8.2", "1.8.2", releases));
  validateVersion("1.10.0", "1.10.0", releases);
});

function workspace(t) {
  const dir = mkdtempSync(join(tmpdir(), "launchpad-release-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
}

test("a missing or altered asset fails verification", (t) => {
  const path = join(workspace(t), archive);
  writeFileSync(path, "original");
  const files = [[archive, path]];
  const draft = { isDraft: true, targetCommitish: "abc", assets: [] };
  assert.throws(() => verifyDraft(draft, files, "abc"));
  draft.assets.push({
    name: archive,
    state: "uploaded",
    digest: "sha256:" + createHash("sha256").update("original").digest("hex"),
  });
  verifyDraft(draft, files, "abc");
  assert.throws(() => verifyDraft(draft, files, "bad"));
  assert.throws(() => verifyDraft({ ...draft, isDraft: false }, files, "abc"));
  writeFileSync(path, "altered");
  assert.throws(() => verifyDraft(draft, files, "abc"));
});

test("the GitHub command prepares a draft pinned to the tested commit and never publishes", (t) => {
  const dir = workspace(t);
  const files = ["Launchpad.dmg", archive, archive + ".sig"];
  for (const file of files) writeFileSync(join(dir, file), file);
  writeManifest(dir, "1.2.3", "Release notes");
  const commands = [];
  function gh(program, ...args) {
    assert.equal(program, "gh");
    commands.push(args);
    if (args[1] === "view")
      return JSON.stringify({
        databaseId: 7,
        isDraft: true,
        targetCommitish: "abc",
        url: "draft",
      });
    if (args[0] === "api") {
      const assets = [...files, "latest.json"].map((name) => ({
        state: "uploaded",
        name,
        digest:
          "sha256:" +
          createHash("sha256")
            .update(readFileSync(join(dir, name)))
            .digest("hex"),
      }));
      return JSON.stringify({ assets });
    }
  }
  createDraft("1.2.3", "abc", dir, gh);
  assert.equal(commands.length, 3);
  const [create, view, api] = commands;
  assert.deepEqual(create.slice(0, 3), ["release", "create", "v1.2.3"]);
  assert.ok(create.includes("--draft"));
  assert.equal(create[create.indexOf("--target") + 1], "abc");
  assert.deepEqual(view.slice(0, 2), ["release", "view"]);
  assert.deepEqual(api, ["api", "repos/xLusyo/Launchpad/releases/7"]);
});

test("preflight requires a writable public repository and matching remote commit and tag", () => {
  function check({
    isPrivate = false,
    push = true,
    commit = "abc",
    tag = "",
  } = {}) {
    preflight("1.2.3", "abc", (program, ...args) => {
      if (program === "cargo")
        return JSON.stringify({
          packages: [{ name: "launchpad", version: "1.2.3" }],
        });
      if (program === "git") return tag;
      assert.equal(program, "gh");
      assert.equal(args[0], "api");
      if (args[1] === "repos/xLusyo/Launchpad")
        return JSON.stringify({ private: isPrivate, permissions: { push } });
      if (args[1] === "repos/xLusyo/Launchpad/commits/abc") return commit;
      assert.equal(args.at(-1), "repos/xLusyo/Launchpad/releases");
      return "[[]]";
    });
  }
  check();
  check({ tag: "object\trefs/tags/v1.2.3\nabc\trefs/tags/v1.2.3^{}" });
  assert.throws(() => check({ isPrivate: true }), /public/);
  assert.throws(() => check({ push: false }), /write access/);
  assert.throws(() => check({ commit: "other" }), /Push/);
  assert.throws(() => check({ tag: "other\trefs/tags/v1.2.3" }), /remote tag/);
});
