// Launch only a copied bank and a fresh user profile. No global installation.
import { spawnSync } from "node:child_process";
import {
  existsSync,
  cpSync,
  mkdtempSync,
  mkdirSync,
  writeFileSync,
  readFileSync,
  rmSync,
} from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const dev = resolve(root, "editors/vscode");
const packaged = process.argv.includes("--packaged");
const binary = resolve(
  process.env.AXIOVEN_BIN ??
    join(
      root,
      packaged ? "target/distribution/release/axioven" : "target/debug/axioven",
    ),
);
const cli =
  process.env.VSCODE_BIN ??
  (process.platform === "darwin"
    ? "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code"
    : "code");
if (
  !existsSync(binary) ||
  (!packaged && !existsSync(join(dev, "node_modules/vscode-languageclient")))
)
  throw new Error("Build the CLI and install the editor dependencies first");
const temp = mkdtempSync(join(tmpdir(), "axioven-vscode-"));
let extension = dev;
if (packaged) {
  const { version } = JSON.parse(
    readFileSync(join(dev, "package.json"), "utf8"),
  );
  const archive =
    process.env.AXIOVEN_VSIX ??
    join(root, "target", "axioven-" + version + ".vsix");
  const result = spawnSync("unzip", ["-q", archive, "-d", temp], {
    encoding: "utf8",
  });
  if (result.status !== 0)
    throw new Error(result.stderr || "Cannot extract local VSIX");
  extension = join(temp, "extension");
}
const workspace = join(temp, "bank");
const profile = join(temp, "profile");
const report = join(workspace, "integration.json");
// Only the checked bank fixture enters this isolated test window.
for (const file of [
  "axioven.toml",
  "specs/account.spec.axv",
  "src/main.axv",
  "src/account.axv",
]) {
  cpSync(join(root, "examples/bank", file), join(workspace, file));
}
mkdirSync(join(profile, "User"), { recursive: true });
writeFileSync(
  join(profile, "User/settings.json"),
  JSON.stringify({
    "axioven.executablePath": binary,
    "telemetry.telemetryLevel": "off",
    "update.mode": "none",
    "workbench.startupEditor": "none",
    "extensions.autoUpdate": false,
    "extensions.autoCheckUpdates": false,
    "debug.openDebug": "neverOpen",
    "debug.internalConsoleOptions": "neverOpen",
  }),
);
const result = spawnSync(
  cli,
  [
    "--new-window",
    "--wait",
    "--disable-workspace-trust",
    "--disable-extensions",
    "--disable-updates",
    "--skip-welcome",
    "--skip-release-notes",
    "--user-data-dir=" + profile,
    "--extensions-dir=" + join(temp, "extensions"),
    "--extensionDevelopmentPath=" + extension,
    "--extensionTestsPath=" + join(dev, "test/host.cjs"),
    workspace,
  ],
  { encoding: "utf8", timeout: 100000 },
);
if (!existsSync(report) || result.status !== 0) {
  console.error("Isolated profile", temp);
  console.error(
    result.error ?? "",
    result.stdout?.slice(-1800),
    result.stderr?.slice(-1800),
  );
  if (existsSync(report)) console.error(readFileSync(report, "utf8"));
  process.exitCode = 1;
} else {
  const evidence = JSON.parse(readFileSync(report, "utf8"));
  if (!evidence.passed) throw new Error(temp + " " + JSON.stringify(evidence));
  console.log(evidence);
  rmSync(temp, { recursive: true, force: true, maxRetries: 3 });
}
