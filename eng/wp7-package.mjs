import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { spawnSync } from "node:child_process";
import { lstatSync, readFileSync, readdirSync, realpathSync } from "node:fs";
import { resolve, sep } from "node:path";
import { gunzipSync } from "node:zlib";

const files = {
  cli: ["LICENSE", "PROVENANCE.json", "SHA256SUMS", "bin/cssassay"],
  playground: ["LICENSE", "PROVENANCE.json", "SHA256SUMS", "app.js", "index.html", "styles.css",
    "pkg/cssassay_web.js", "pkg/cssassay_web_bg.wasm"],
};
const directories = { cli: ["bin"], playground: ["pkg"] };
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const same = (actual, expected) => assert.deepEqual([...actual].sort(), [...expected].sort());

function relative(name) {
  assert.ok(name && !name.startsWith("/") && !name.includes("\\"), `WP7 unsafe path: ${name}`);
  const parts = name.split("/");
  assert.ok(parts.every((part) => part && part !== "." && part !== ".."), `WP7 unsafe path: ${name}`);
  return name;
}

function text(header, start, length) {
  const bytes = header.subarray(start, start + length);
  const end = bytes.indexOf(0);
  return bytes.subarray(0, end < 0 ? length : end).toString("utf8");
}

function octal(header, start, length) {
  const value = text(header, start, length).trim();
  assert.match(value, /^[0-7]+$/u, "WP7 unsupported tar numeric field");
  return Number.parseInt(value, 8);
}

function archive(root, kind) {
  const bytes = gunzipSync(readFileSync(root));
  const entries = [];
  const names = new Set();
  let offset = 0;
  while (offset + 512 <= bytes.length) {
    const header = bytes.subarray(offset, offset + 512);
    offset += 512;
    if (header.every((value) => value === 0)) {
      assert.ok(bytes.subarray(offset).every((value) => value === 0), "WP7 nonzero tar trailer");
      break;
    }
    const expected = octal(header, 148, 8);
    const checksum = [...header].reduce((total, value, index) => total + (index >= 148 && index < 156 ? 32 : value), 0);
    assert.equal(checksum, expected, "WP7 tar header checksum mismatch");
    const size = octal(header, 124, 12);
    const type = String.fromCharCode(header[156] || 48);
    assert.ok(type === "0" || type === "5", `WP7 unsupported archive member type: ${type}`);
    const prefix = text(header, 345, 155);
    const name = (prefix ? prefix + "/" : "") + text(header, 0, 100);
    const directory = type === "5";
    const normalized = directory && name.endsWith("/") ? name.slice(0, -1) : name;
    relative(normalized);
    assert.ok(!names.has(name), `WP7 duplicate archive member: ${name}`);
    names.add(name);
    assert.ok(offset + size <= bytes.length, "WP7 truncated archive member");
    const payload = bytes.subarray(offset, offset + size);
    assert.ok(directory ? size === 0 : true);
    entries.push({ name, type: directory ? "directory" : "file", bytes: size,
      sha256: directory ? null : sha256(payload) });
    offset += Math.ceil(size / 512) * 512;
  }
  assert.ok(offset <= bytes.length && entries.length > 0, "WP7 incomplete archive");
  return entries;
}

function regular(root, name) {
  relative(name);
  const lexicalRoot = resolve(root);
  const rootStat = lstatSync(lexicalRoot);
  assert.ok(rootStat.isDirectory() && !rootStat.isSymbolicLink(), "WP7 package root must be a real directory");
  let current = realpathSync(lexicalRoot);
  const rootReal = current;
  const parts = name.split("/");
  for (const part of parts) {
    current = resolve(current, part);
    const stat = lstatSync(current);
    assert.ok(!stat.isSymbolicLink(), `WP7 symbolic link rejected: ${name}`);
    assert.ok(stat.isDirectory() || (stat.isFile() && part === parts.at(-1)), `WP7 non-regular member: ${name}`);
  }
  const resolved = realpathSync(current);
  assert.ok(resolved === rootReal || resolved.startsWith(rootReal + sep), `WP7 path escapes package: ${name}`);
  assert.ok(lstatSync(current).isFile(), `WP7 non-regular member: ${name}`);
  assert.equal(lstatSync(current).nlink, 1, `WP7 multiply linked payload rejected: ${name}`);
  return current;
}

function extracted(root, kind) {
  const lexicalRoot = resolve(root);
  const rootStat = lstatSync(lexicalRoot);
  assert.ok(rootStat.isDirectory() && !rootStat.isSymbolicLink(), "WP7 package root must be a real directory");
  const actualFiles = [];
  const actualDirectories = [];
  const walk = (directory, parts) => {
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      const path = [...parts, entry.name];
      const name = path.join("/");
      assert.ok(!entry.isSymbolicLink(), `WP7 symbolic link rejected: ${name}`);
      if (entry.isDirectory()) {
        actualDirectories.push(name);
        walk(resolve(directory, entry.name), path);
      } else {
        assert.ok(entry.isFile(), `WP7 special file rejected: ${name}`);
        actualFiles.push(name);
        regular(root, name);
      }
    }
  };
  walk(root, []);
  same(actualFiles, files[kind]);
  same(actualDirectories, directories[kind]);
  const manifest = new Map();
  for (const line of readFileSync(resolve(root, "SHA256SUMS"), "utf8").split("\n").filter(Boolean)) {
    const match = line.match(/^([0-9a-f]{64})  [.]\/(.+)$/u);
    assert.ok(match, `WP7 invalid manifest line: ${line}`);
    const [, digest, name] = match;
    relative(name);
    assert.ok(!manifest.has(name), `WP7 duplicate manifest entry: ${name}`);
    manifest.set(name, digest);
  }
  same(manifest.keys(), files[kind].filter((name) => name !== "SHA256SUMS"));
  const identities = [];
  for (const name of files[kind]) {
    const path = regular(root, name);
    const digest = sha256(readFileSync(path));
    if (name !== "SHA256SUMS") assert.equal(digest, manifest.get(name), `WP7 packaged file mismatch: ${name}`);
    identities.push({ name, sha256: digest });
  }
  if (kind === "playground") {
    const wasm = readFileSync(regular(root, "pkg/cssassay_web_bg.wasm"));
    assert.ok(wasm.length > 8 && wasm.subarray(0, 4).equals(Buffer.from([0, 97, 115, 109])), "WP7 invalid Wasm module");
    assert.equal(wasm.readUInt32LE(4), 1, "WP7 unsupported Wasm version");
  }
  return { schemaVersion: "cssassay-wp7-package/1", kind, files: identities };
}

function source(root, revision) {
  assert.match(revision, /^[a-f0-9]{40}$/, "WP7 expected a full Git revision");
  const env = { ...process.env, GIT_NO_REPLACE_OBJECTS: "1", GIT_NO_LAZY_FETCH: "1" };
  const listing = spawnSync("git", ["ls-tree", "-r", "-z", "--full-tree", revision], {
    cwd: root, env, encoding: null, maxBuffer: 16 * 1024 * 1024,
  });
  assert.equal(listing.status, 0, "WP7 cannot read the declared Git tree");
  const names = [];
  for (const record of listing.stdout.toString("utf8").split("\0").filter(Boolean)) {
    const tab = record.indexOf("\t");
    assert.ok(tab > 0, "WP7 invalid Git tree record");
    const [mode, type, object] = record.slice(0, tab).split(" ");
    const name = record.slice(tab + 1);
    relative(name);
    assert.equal(type, "blob", `WP7 non-blob source input: ${name}`);
    assert.ok(mode === "100644" || mode === "100755", `WP7 unsupported source mode: ${name}`);
    const path = resolve(root, name);
    const stat = lstatSync(path);
    assert.ok(stat.isFile() && !stat.isSymbolicLink(), `WP7 source is not a regular file: ${name}`);
    assert.equal(stat.nlink, 1, `WP7 multiply linked source input: ${name}`);
    assert.equal(Boolean(stat.mode & 0o100), mode === "100755", `WP7 source owner executable mode differs: ${name}`);
    const blob = spawnSync("git", ["cat-file", "blob", object], {
      cwd: root, env, encoding: null, maxBuffer: 64 * 1024 * 1024,
    });
    assert.equal(blob.status, 0, `WP7 cannot read source blob: ${name}`);
    assert.ok(readFileSync(path).equals(blob.stdout), `WP7 source differs from Git blob: ${name}`);
    names.push(name);
  }
  assert.ok(names.length > 0, "WP7 empty Git source tree");
  return { schemaVersion: "cssassay-wp7-source/1", revision, files: names.length };
}

function extractionRoots(root, expected) {
  const lexicalRoot = resolve(root);
  const stat = lstatSync(lexicalRoot);
  assert.ok(stat.isDirectory() && !stat.isSymbolicLink(), "WP7 extraction root must be a real directory");
  const entries = readdirSync(lexicalRoot, { withFileTypes: true });
  same(entries.map((entry) => entry.name), expected);
  for (const entry of entries) {
    assert.ok(entry.isDirectory() && !entry.isSymbolicLink(), `WP7 unexpected extracted root: ${entry.name}`);
  }
  return { schemaVersion: "cssassay-wp7-extraction/1", roots: [...expected].sort() };
}

function native(path, target) {
  const bytes = readFileSync(path);
  assert.ok(bytes.length > 20 && bytes.subarray(0, 4).equals(Buffer.from([127, 69, 76, 70])), "WP7 native binary is not ELF");
  assert.equal(bytes[4], 2, "WP7 native binary is not 64-bit");
  assert.equal(bytes[5], 1, "WP7 native binary is not little-endian");
  assert.ok([0, 3].includes(bytes[7]), "WP7 unexpected native OS ABI");
  const machines = { "x86_64-unknown-linux-gnu": 62, "aarch64-unknown-linux-gnu": 183 };
  assert.equal(target in machines, true, `WP7 unsupported executed target: ${target}`);
  const machine = bytes.readUInt16LE(18);
  assert.equal(machine, machines[target], "WP7 native binary target mismatch");
  return { target, elfClass: 64, endian: "little", machine };
}

const [mode, root, kind, expectedTarget] = process.argv.slice(2);
if (mode === "archive") {
  const entries = archive(root, kind);
  const expectedFiles = files[kind].map((name) => `${expectedTarget}/${name}`);
  const expectedDirectories = [`${expectedTarget}/`, ...directories[kind].map((name) => `${expectedTarget}/${name}/`)];
  same(entries.filter((entry) => entry.type === "file").map((entry) => entry.name), expectedFiles);
  same(entries.filter((entry) => entry.type === "directory").map((entry) => entry.name), expectedDirectories);
  console.log(JSON.stringify({ schemaVersion: "cssassay-wp7-archive/1", kind, entries }, null, 2));
} else if (mode === "extracted") {
  console.log(JSON.stringify(extracted(root, kind), null, 2));
} else if (mode === "source") {
  console.log(JSON.stringify(source(root, kind), null, 2));
} else if (mode === "roots") {
  console.log(JSON.stringify(extractionRoots(root, [kind, expectedTarget]), null, 2));
} else if (mode === "native") {
  console.log(JSON.stringify(native(root, kind), null, 2));
} else {
  throw new Error("WP7 validator mode must be archive, extracted, source, roots or native");
}
