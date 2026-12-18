// Select the target for the running Node process.
// Probe the native protocol version before handing it a job.
import { createRequire } from "node:module";
import { execFileSync, spawnSync } from "node:child_process";

const require = createRequire(import.meta.url);
const { name, version, optionalDependencies } = require("../package.json");
const supported = Object.keys(optionalDependencies).map((key) =>
  key.slice(name.length + 1),
);

export function platform(os, cpu, glibc) {
  const suffix = os === "linux" ? (glibc ? "-glibc" : "-musl") : "";
  return os + "-" + cpu + suffix;
}

function currentTarget() {
  const glibc =
    process.platform === "linux" &&
    process.report.getReport().header.glibcVersionRuntime;
  return platform(process.platform, process.arch, glibc);
}

const suffix = process.platform === "win32" ? ".exe" : "";

export function encoder(override = process.env.LIGHTBAKE_BASISU) {
  const target = currentTarget();
  if (supported.includes(target)) {
    try {
      return require.resolve(name + "-" + target + "/basisu" + suffix);
    } catch (error) {
      if (error.code !== "MODULE_NOT_FOUND") throw error;
    }
  }
  return override || "basisu";
}

export function binary(override = process.env.LIGHTBAKE_BINARY) {
  const target = currentTarget();
  const pkg = name + "-" + target;
  const exe = "lightbake-native" + suffix;
  try {
    if (!override && !supported.includes(target))
      throw Error("Unsupported platform");
    const path = override || require.resolve(pkg + "/" + exe);
    const probe = spawnSync(path, ["--version"], {
      encoding: "utf8",
      timeout: 5000,
    });
    if (probe.error) throw probe.error;
    if (
      probe.status !== 0 ||
      probe.stdout.trim() !== "lightbake-native " + version
    )
      throw Error("Expected lightbake-native " + version);
    return path;
  } catch (error) {
    throw Error(
      `Cannot run ${override || pkg} on ${target}: ${error.message}\n` +
        `Supported platforms: ${supported.join(", ")}.\n` +
        "Reinstall with optional dependencies or set LIGHTBAKE_BINARY to a matching executable.",
    );
  }
}

export function runNative(dir) {
  const path = binary();
  const options = { stdio: "inherit" };
  if (process.platform === "darwin")
    execFileSync("/usr/bin/nice", ["-n", "10", path, dir], options);
  else execFileSync(path, [dir], options);
}
