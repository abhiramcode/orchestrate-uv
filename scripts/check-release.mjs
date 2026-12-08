// Release sanity check (docs/RELEASING.md). Usage: node scripts/check-release.mjs [tag]
// - The version in package.json, Cargo.toml ([workspace.package]) and src-tauri/tauri.conf.json must match,
//   and match the tag (v<version>) when one is given. Mismatch = exit 1.
// - Warns (doesn't fail) while the updater still has its placeholder repo / public key.
import { readFileSync } from "node:fs";

const read = (p) => readFileSync(new URL(`../${p}`, import.meta.url), "utf8");

const pkg = JSON.parse(read("package.json")).version;
const cargo = /\[workspace\.package\][^[]*?\nversion\s*=\s*"([^"]+)"/s.exec(read("Cargo.toml"))?.[1];
const conf = JSON.parse(read("src-tauri/tauri.conf.json"));

const versions = { "package.json": pkg, "Cargo.toml": cargo, "tauri.conf.json": conf.version };
const tag = process.argv[2];
let ok = true;

for (const [file, v] of Object.entries(versions)) {
  if (v !== pkg) {
    console.error(`✗ ${file} has version ${v ?? "(none)"}, package.json has ${pkg}`);
    ok = false;
  }
}
if (tag?.startsWith("v") && tag.slice(1) !== pkg) {
  console.error(`✗ tag ${tag} doesn't match version ${pkg}`);
  ok = false;
}

const updater = conf.plugins?.updater ?? {};
if (
  updater.pubkey === "UPDATER_PUBKEY_NOT_SET" ||
  (updater.endpoints ?? []).some((e) => e.includes("OWNER/REPO"))
) {
  console.warn("! updater still has placeholders: this build will say 'automatic updates aren't set up'.");
}

if (ok) console.log(`✓ version ${pkg} is consistent${tag ? ` with ${tag}` : ""}`);
process.exit(ok ? 0 : 1);
