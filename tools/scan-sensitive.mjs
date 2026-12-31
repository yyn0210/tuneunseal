#!/usr/bin/env node
// Fail-closed scan for removed high-risk capabilities, private-plugin
// identifiers and credentials in the public TuneUnseal repository and its
// release artifacts.
//
// Usage:
//   node tools/scan-sensitive.mjs source [--root <dir>]
//   node tools/scan-sensitive.mjs artifacts <path> [<path> ...]
//
// Exit codes: 0 clean, 1 forbidden matches found, 2 usage / missing input.

import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';

const USAGE = `用法:
  node tools/scan-sensitive.mjs source [--root <目录>]
  node tools/scan-sensitive.mjs artifacts <产物路径>...`;

// Paths allowed to mention deprecated words/format ids in explanatory context.
const DECRYPT_WORD_ALLOW = (rel) =>
  rel === 'README.md' ||
  rel.startsWith('docs/') ||
  rel === 'crates/tuneunseal-core/src/store.rs' ||
  rel === 'crates/tuneunseal-core/src/library.rs' ||
  rel === 'crates/tuneunseal-app/src/cli.rs' ||
  rel === 'crates/tuneunseal-app/tests/cli_tests.rs';

const ENCRYPTED_FORMAT_ALLOW = (rel) =>
  rel === 'README.md' ||
  rel.startsWith('docs/') ||
  rel === 'crates/tuneunseal-core/src/library.rs' ||
  rel === 'crates/tuneunseal-core/src/tags.rs' ||
  rel === 'crates/tuneunseal-app/src/cli.rs' ||
  rel === 'crates/tuneunseal-app/tests/cli_tests.rs';

// Compliance/policy files legitimately document why `ncm2mp3` and the removed
// dependencies are banned. They may name the removed dependency, but the
// dependency must not re-enter Cargo.toml, Cargo.lock, source or artifacts.
const REMOVED_DEPENDENCY_ALLOW = (rel) =>
  rel === 'THIRD_PARTY_NOTICES.md' ||
  rel.endsWith('/THIRD_PARTY_NOTICES.md') ||
  rel === 'deny.toml' ||
  rel === 'tools/generate_third_party_notices.py' ||
  rel === 'tools/check_compliance_artifacts.py' ||
  rel.startsWith('docs/');

// `binary` rules also run against compiled installers and binaries. Rules for
// documentation-only wording (e.g. the rejected `decrypt` CLI word, unsupported
// encrypted container extensions listed in README/library.rs) are source-only.
const RULES = [
  { id: 'private-repo', re: /tuneunseal-plugins/i },
  { id: 'removed-dependency', re: /ncm2mp3/i, allow: REMOVED_DEPENDENCY_ALLOW },
  {
    id: 'removed-crypto-api',
    re: /CryptoError|CryptoMeta|DecryptOutcome|RequestedFamily|decrypt_to_file|decrypt_input|decrypt_cached|export_decrypted|decrypt_tencent_tea|QmcCipher|tea_decrypt_block|\bfn decrypt\b|::decrypt\b|crate::crypto\b|\bmod crypto\b/,
  },
  {
    id: 'protocol-key',
    re: /qm-gw-7c1f4e9a2b8d5360e1a7c4f9b2d8036c|963B7AA0D21511ED807EE5846EC87D20|MoOtOiTvINGwd2E6n0E1i7L5t2IoOoNk|QQMusic EncV2,Key:|DERIVE_V2_KEY[12]|RAW_KEY_PREFIX_V2|\bVPRKEY\b/,
  },
  {
    id: 'legacy-protocol',
    re: /GATEWAY_[A-Z]|MIGU_[A-Z]|X-Qing-|QINGMUSIC_|LEGACY_SOURCE_ORDER|haitangw|qingmusic|qingting/i,
  },
  {
    id: 'platform-brand',
    // `kugou-crypto` is the historical removed dependency's package name, not a
    // platform brand claim; all other `kugou` mentions remain forbidden.
    re: /kuwo|kugou(?!-crypto)|netease|yinyueku|qishui|migu(?:[_./]|音乐|\b)|jadeite\.migu|music\.163\.com|QQ\s*音乐|网易云音乐|酷我音乐|酷狗音乐|咪咕音乐|青听音乐|喜马拉雅/i,
  },
  { id: 'private-plugin', re: /decrypt-tool/i },
  { id: 'removed-download-api', re: /download_cover|download_track\b/i },
  {
    id: 'custom-source',
    // `SourceKind` must not match unrelated symbols such as GPUI/Wayland's
    // `DataSourceKind`; allow a leading digit for legacy Rust v0 mangled names.
    re: /(?<![A-Za-z])(?:SourceManifest|SourceConfig|SourceKind)\b|source-manifest|custom-source|自定义音源/i,
  },
  { id: 'decrypt-word', re: /\bdecrypt(?:ed|ion|ing|s)?\b/i, allow: DECRYPT_WORD_ALLOW, binary: false },
  {
    id: 'encrypted-format-id',
    re: /\b(?:ncm|qmc|kgm|kwm|mg3d|mflac|mgg|vpr|kgma)\b/i,
    allow: ENCRYPTED_FORMAT_ALLOW,
    binary: false,
  },
];

const BANNED_FILE_NAMES = [
  { id: 'plugin-package', re: /\.tupkg$/i, message: '插件包 .tupkg 不得进入公开源码或发布产物' },
  { id: 'wasm-artifact', re: /\.wasm$/i, message: '公开源码/产物不得包含 WASM 插件二进制' },
  { id: 'secret-store', re: /(?:\.vault\.key|\.secrets\.json)$/i, message: '密钥库文件不得进入公开源码或发布产物' },
  { id: 'audit-log', re: /(?:^|\/)plugin-audit\.log$/i, message: '插件审计日志不得进入公开源码或发布产物' },
  { id: 'private-repo-name', re: /tuneunseal-plugins/i, message: '不得包含私有插件仓库名称' },
];

function toPosix(p) {
  return p.replace(/\\/g, '/');
}

function loadCleanExcludes(root) {
  const file = path.join(root, 'tools', 'git-sync', 'clean-excludes.txt');
  const entries = [];
  if (!fs.existsSync(file)) return entries;
  for (const raw of fs.readFileSync(file, 'utf8').replace(/\r\n/g, '\n').split('\n')) {
    const line = raw.trim();
    if (!line || line.startsWith('#')) continue;
    entries.push(line);
  }
  return entries;
}

const ALWAYS_SKIP_DIRS = new Set([
  '.git',
  'target',
  'dist',
  'node_modules',
  '.codegraph',
  '.multica',
  '.opencode',
  '.comet',
  '.codex',
  '.workbuddy',
  '.dsh',
  '.zcode',
  '.idea',
  '.vscode',
]);

// The scanner itself contains the forbidden patterns it searches for.
const SELF_PATHS = new Set(['tools/scan-sensitive.mjs']);

function isExcluded(rel, excludes) {
  const segments = rel.split('/');
  if (segments.some((s) => ALWAYS_SKIP_DIRS.has(s))) return true;
  for (const entry of excludes) {
    if (entry.endsWith('/')) {
      const dir = entry.slice(0, -1);
      if (rel === dir || rel.startsWith(`${dir}/`)) return true;
    } else if (rel === entry) {
      return true;
    }
  }
  return false;
}

function walk(root, excludes) {
  const files = [];
  const visit = (abs, relDir) => {
    let entries;
    try {
      entries = fs.readdirSync(abs, { withFileTypes: true });
    } catch (err) {
      throw new Error(`无法读取目录 ${abs}: ${err.message}`);
    }
    entries.sort((a, b) => a.name.localeCompare(b.name));
    for (const entry of entries) {
      const rel = relDir ? `${relDir}/${entry.name}` : entry.name;
      if (isExcluded(rel, excludes)) continue;
      const childAbs = path.join(abs, entry.name);
      if (entry.isSymbolicLink()) continue;
      if (entry.isDirectory()) visit(childAbs, rel);
      else if (entry.isFile()) files.push({ abs: childAbs, rel });
    }
  };
  visit(root, '');
  return files;
}

function checkFileName(rel, violations, context) {
  for (const rule of BANNED_FILE_NAMES) {
    if (rule.re.test(rel)) {
      violations.push({ ...context, rule: rule.id, message: rule.message, line: null, snippet: rel });
    }
  }
}

function listSourceFiles(root, excludes) {
  try {
    const out = execFileSync('git', ['-C', root, 'ls-files', '-z', '-co', '--exclude-standard'], {
      encoding: 'utf8',
      maxBuffer: 128 * 1024 * 1024,
      stdio: ['ignore', 'pipe', 'ignore'],
    });
    return out
      .split('\0')
      .filter(Boolean)
      .map((rel) => toPosix(rel))
      .filter((rel) => !SELF_PATHS.has(rel) && !isExcluded(rel, excludes))
      .map((rel) => ({ abs: path.join(root, rel), rel }))
      .filter(({ abs }) => {
        try {
          return fs.lstatSync(abs).isFile();
        } catch {
          return false;
        }
      });
  } catch {
    return walk(root, excludes).filter(({ rel }) => !SELF_PATHS.has(rel));
  }
}

function scanSource(root, excludes) {
  const violations = [];
  const files = listSourceFiles(root, excludes);
  for (const { abs, rel } of files) {
    checkFileName(rel, violations, { file: rel });
    let buf;
    try {
      buf = fs.readFileSync(abs);
    } catch (err) {
      violations.push({ file: rel, rule: 'unreadable', message: err.message, line: null, snippet: '' });
      continue;
    }
    // Skip binary content (icons, audio fixtures, images): their file name is
    // still checked above, and lossy text decoding of random bytes produces
    // false positives such as `qmc` inside binary chunks.
    if (buf.subarray(0, 8192).includes(0)) continue;
    const text = buf.toString('utf8');
    const lines = text.replace(/\r\n/g, '\n').split('\n');
    for (const rule of RULES) {
      if (rule.allow && rule.allow(rel)) continue;
      for (let i = 0; i < lines.length; i++) {
        const line = lines[i];
        if (line.length > 4096 && !rule.re.test(line)) continue;
        if (rule.re.test(line)) {
          violations.push({
            file: rel,
            rule: rule.id,
            line: i + 1,
            snippet: line.trim().slice(0, 200),
          });
        }
      }
    }
  }
  return { files: files.length, violations };
}

function sanitizeSnippet(text) {
  return text
    .replace(/[\u0000-\u001f\u007f]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, 200);
}

// Compressed/archive containers hold high-entropy bytes; running text regexes
// over them produces random false positives (e.g. four ASCII letters inside a
// gzip stream). Their extracted payloads are scanned separately by the
// platform jobs (target/release/tuneunseal[.exe], target/package/*), while
// compressed containers are still checked by file name and verified by the
// platform/compliance checks.
function isCompressedContainer(displayRel, raw) {
  const base = displayRel.split('/').pop() ?? displayRel;
  if (/\.(?:tar\.gz|tgz|gz|xz|bz2|zip|deb|rpm|dmg|7z)$/i.test(base)) return true;
  if (/^TuneUnseal-.+-Setup\.exe$/i.test(base)) return true;
  if (raw.length >= 2 && raw[0] === 0x1f && raw[1] === 0x8b) return true;
  if (raw.length >= 4 && raw[0] === 0x50 && raw[1] === 0x4b && raw[2] === 0x03 && raw[3] === 0x04) return true;
  if (raw.length >= 8 && raw.subarray(0, 8).toString('latin1') === '!<arch>\n') return true;
  if (raw.length >= 6 && raw.subarray(0, 6).equals(Buffer.from([0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00]))) return true;
  if (raw.length >= 3 && raw.subarray(0, 3).toString('latin1') === 'BZh') return true;
  if (raw.length >= 6 && raw.subarray(0, 6).equals(Buffer.from([0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c]))) return true;
  if (raw.length >= 512 && raw.subarray(raw.length - 512, raw.length - 508).toString('latin1') === 'koly') return true;
  return false;
}

function scanArtifacts(targets) {
  const violations = [];
  let fileCount = 0;
  const binaryRules = RULES.filter((rule) => rule.binary !== false);
  const visitPath = (abs, displayRel) => {
    const stat = fs.lstatSync(abs);
    if (stat.isSymbolicLink()) return;
    if (stat.isDirectory()) {
      const entries = fs.readdirSync(abs, { withFileTypes: true });
      entries.sort((a, b) => a.name.localeCompare(b.name));
      for (const entry of entries) {
        const childRel = displayRel ? `${displayRel}/${entry.name}` : entry.name;
        visitPath(path.join(abs, entry.name), childRel);
      }
      return;
    }
    if (!stat.isFile()) return;
    fileCount += 1;
    checkFileName(displayRel, violations, { file: displayRel });
    const raw = fs.readFileSync(abs);
    if (isCompressedContainer(displayRel, raw)) return;
    const text = raw.toString('utf8');
    for (const rule of binaryRules) {
      if (rule.allow && rule.allow(displayRel)) continue;
      const re = new RegExp(rule.re.source, rule.re.flags.replace('g', ''));
      const match = re.exec(text);
      if (match) {
        const start = Math.max(0, match.index - 40);
        const end = Math.min(text.length, match.index + match[0].length + 60);
        violations.push({
          file: displayRel,
          rule: rule.id,
          line: null,
          snippet: sanitizeSnippet(text.slice(start, end)),
        });
      }
    }
  };
  for (const target of targets) {
    const abs = path.resolve(target);
    if (!fs.existsSync(abs)) {
      throw new Error(`产物路径不存在: ${target}`);
    }
    visitPath(abs, toPosix(path.basename(abs)));
  }
  return { files: fileCount, violations };
}

function printViolations(scope, violations) {
  for (const v of violations) {
    const location = v.line ? `${v.file}:${v.line}` : v.file;
    console.error(`[scan-sensitive] ${scope} 命中 ${v.rule} @ ${location}`);
    if (v.snippet) console.error(`  ${v.snippet}`);
  }
}

function main() {
  const args = process.argv.slice(2);
  if (args.length === 0 || args[0] === '--help' || args[0] === '-h') {
    console.log(USAGE);
    process.exit(args.length === 0 ? 2 : 0);
  }
  const mode = args[0];
  try {
    if (mode === 'source') {
      let root = process.cwd();
      const rest = args.slice(1);
      if (rest.length === 1 && rest[0] === '--root') throw new Error('--root 需要目录参数');
      for (let i = 0; i < rest.length; i++) {
        if (rest[i] === '--root' && i + 1 < rest.length) {
          root = path.resolve(rest[++i]);
        } else {
          throw new Error(`未知参数: ${rest[i]}`);
        }
      }
      if (!fs.existsSync(root) || !fs.statSync(root).isDirectory()) {
        throw new Error(`源码根目录不存在: ${root}`);
      }
      const excludes = loadCleanExcludes(root);
      const { files, violations } = scanSource(root, excludes);
      if (violations.length > 0) {
        printViolations('source', violations);
        console.error(`[scan-sensitive] 失败：${violations.length} 处禁止项（扫描 ${files} 个文件）`);
        process.exit(1);
      }
      console.log(`[scan-sensitive] 通过：源码 ${files} 个文件未发现禁止项`);
      return;
    }
    if (mode === 'artifacts') {
      const targets = args.slice(1);
      if (targets.length === 0) throw new Error('artifacts 模式需要至少一个产物路径');
      const { files, violations } = scanArtifacts(targets);
      if (violations.length > 0) {
        printViolations('artifacts', violations);
        console.error(`[scan-sensitive] 失败：${violations.length} 处禁止项（扫描 ${files} 个产物文件）`);
        process.exit(1);
      }
      console.log(`[scan-sensitive] 通过：产物 ${files} 个文件未发现禁止项`);
      return;
    }
    throw new Error(`未知模式: ${mode}`);
  } catch (err) {
    console.error(`[scan-sensitive] 错误：${err.message}`);
    console.error(USAGE);
    process.exit(2);
  }
}

main();
