import { execSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readdirSync } from "node:fs";
import { basename, join } from "node:path";

const BUNDLE_ROOT = join("target", "release", "bundle");
const OUT_DIR = "release-builds";
const INSTALLER_EXTENSIONS = new Set([
  ".exe",
  ".msi",
  ".dmg",
  ".appimage",
  ".deb",
  ".rpm",
]);

function collectInstallers(dir, results = []) {
  if (!existsSync(dir)) {
    return results;
  }
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      collectInstallers(full, results);
    } else {
      const lower = entry.name.toLowerCase();
      for (const ext of INSTALLER_EXTENSIONS) {
        if (lower.endsWith(ext)) {
          results.push(full);
          break;
        }
      }
    }
  }
  return results;
}

execSync("pnpm tauri build", { stdio: "inherit" });

mkdirSync(OUT_DIR, { recursive: true });
const installers = collectInstallers(BUNDLE_ROOT);
for (const file of installers) {
  copyFileSync(file, join(OUT_DIR, basename(file)));
}

execSync("cargo clean", { stdio: "inherit" });
process.stdout.write(
  `Copied ${installers.length} installer(s) to ${OUT_DIR}/ and cleaned target/\n`,
);
