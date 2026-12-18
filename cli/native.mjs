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

export function binary(override = process.env.LIGHTBAKE_BINARY) {
  const glibc =
    process.platform === "linux" &&
    process.report.getReport().header.glibcVersionRuntime;
  const target = platform(process.platform, process.arch, glibc);
  const pkg = name + "-" + target;
  const exe =
    process.platform === "win32" ? "lightbake-native.exe" : "lightbake-native";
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
    execFileSync("nice", ["-n", "10", path, dir], options);
  else execFileSync(path, [dir], options);
}
