// Keep platform metadata and the resolver in sync.
// Reject missing executables and unrelated version probes.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { binary, encoder, platform } from "../cli/native.mjs";

const manifest = (dir) =>
  JSON.parse(readFileSync(dir + "/package.json", "utf8"));
const root = manifest(".");

test("all supported targets have an exact optional package", () => {
  const targets = [
    "darwin-arm64",
    "darwin-x64",
    "linux-x64-glibc",
    "linux-x64-musl",
    "linux-arm64-glibc",
    "win32-x64",
  ];
  assert.equal(Object.keys(root.optionalDependencies).length, targets.length);
  for (const target of targets) {
    const pkg = manifest("npm/" + target);
    assert.equal(
      platform(pkg.os[0], pkg.cpu[0], pkg.libc?.[0] === "glibc"),
      target,
    );
    assert.equal(pkg.libc?.[0], target.split("-")[2]);
    const suffix = target === "win32-x64" ? ".exe" : "";
    assert.ok(pkg.files.includes("basisu" + suffix));
    assert.ok(pkg.files.includes("licenses"));
    assert.equal(pkg.name, root.name + "-" + target);
    assert.equal(pkg.version, root.version);
    assert.equal(root.optionalDependencies[pkg.name], root.version);
    assert.equal(
      pkg.files[0],
      "lightbake-native" + (pkg.os[0] === "win32" ? ".exe" : ""),
    );
  }
});

test("missing or incompatible override reports supported targets and recovery", () => {
  for (const path of ["./missing-native-baker", process.execPath]) {
    assert.throws(
      () => binary(path),
      /Supported platforms: .*linux-x64-musl.*win32-x64.*\s.*LIGHTBAKE_BINARY/,
    );
  }
});

test("source checkout falls back to the encoder override and PATH", () => {
  assert.equal(encoder("./custom-encoder"), "./custom-encoder");
  assert.equal(encoder(""), "basisu");
});
