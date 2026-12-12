// The app version lives in one place: app/src-tauri/tauri.conf.json.
// Cargo.toml, Cargo.lock and the package.json files carry copies, which this
// script keeps in step.
//
//   node scripts/version.mjs              prints the version
//   node scripts/version.mjs check        fails if a copy differs
//   node scripts/version.mjs check v1.2.3 also fails if the tag differs
//   node scripts/version.mjs set 1.2.3    writes the version everywhere
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const file = (p) => path.join(root, p);
const SEMVER = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$/;

const CONF = "app/src-tauri/tauri.conf.json";
const JSON_COPIES = ["package.json", "app/package.json"];
const CARGO_TOML = "app/src-tauri/Cargo.toml";
const CARGO_LOCK = "app/src-tauri/Cargo.lock";
// The first `version = "..."` after `[package]` / after the shothop entry.
const TOML_RE = /(\[package\][^[]*?\nversion = ")([^"]+)(")/;
const LOCK_RE = /(\[\[package\]\]\nname = "shothop"\nversion = ")([^"]+)(")/;
// The top-level "version" of a JSON file (the first one in the file).
const JSON_RE = /("version":\s*")([^"]+)(")/;

const read = (p) => readFileSync(file(p), "utf8");

function copies() {
  const found = {};
  for (const p of JSON_COPIES) found[p] = JSON.parse(read(p)).version;
  found[CARGO_TOML] = read(CARGO_TOML).match(TOML_RE)?.[2];
  found[CARGO_LOCK] = read(CARGO_LOCK).match(LOCK_RE)?.[2];
  return found;
}

function replaceIn(p, re, version) {
  const text = read(p);
  if (!re.test(text)) throw new Error(`no version found in ${p}`);
  writeFileSync(file(p), text.replace(re, `$1${version}$3`));
}

const [command, arg] = process.argv.slice(2);
const version = JSON.parse(read(CONF)).version;

if (command === undefined) {
  console.log(version);
} else if (command === "check") {
  const problems = [];
  if (!SEMVER.test(version)) problems.push(`${CONF}: "${version}" isn't a semantic version`);
  for (const [p, v] of Object.entries(copies())) {
    if (v !== version) problems.push(`${p}: ${v ?? "no version"} (expected ${version})`);
  }
  if (arg !== undefined && arg !== `v${version}`) {
    problems.push(`tag ${arg} doesn't match the app version (expected v${version})`);
  }
  if (problems.length > 0) {
    console.error(`Version check failed:\n  ${problems.join("\n  ")}`);
    console.error("Fix with: node scripts/version.mjs set <version>");
    process.exit(1);
  }
  console.log(`Version ${version} everywhere${arg ? `, matches ${arg}` : ""}`);
} else if (command === "set" && arg !== undefined) {
  if (!SEMVER.test(arg)) {
    console.error(`"${arg}" isn't a semantic version (for example 1.2.3 or 1.2.3-beta.1)`);
    process.exit(1);
  }
  const conf = read(CONF).replace(JSON_RE, `$1${arg}$3`);
  writeFileSync(file(CONF), conf);
  for (const p of JSON_COPIES) {
    replaceIn(p, JSON_RE, arg);
  }
  replaceIn(CARGO_TOML, TOML_RE, arg);
  replaceIn(CARGO_LOCK, LOCK_RE, arg);
  console.log(`Version set to ${arg}`);
} else {
  console.error("Usage: node scripts/version.mjs [check [tag] | set <version>]");
  process.exit(1);
}
