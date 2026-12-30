#!/usr/bin/env node
/*
  SciArk 发布清单生成/校验（Windows ZIP/NSIS/MSI + macOS Universal DMG + Linux AppImage/DEB + Android APK）。

  core/Cargo.toml 的 [workspace.package] 是版本唯一来源；本脚本只处理与它同版本的
  release/SciArk-<version>-win-x64.zip / -win-x64-setup.exe / -win-x64.msi / -macos-universal.dmg /
  -linux-x64.AppImage / -linux-x64.deb / -android.apk，
  其余旧产物会打印“忽略”，不会混进 assets。

  用法：
    node scripts/release-manifest.mjs
    node scripts/release-manifest.mjs --notes "临时覆盖的发布说明"
    node scripts/release-manifest.mjs --notes-file release/notes.md
    node scripts/release-manifest.mjs --check

  --check 校验现有 manifest.json 与磁盘文件：schema、版本、文件存在性、
  字节数与 SHA-256，并顺带核对 CHECKSUMS.txt；任何一项不符都以非零退出。
*/

import { createHash } from 'node:crypto';
import { createReadStream } from 'node:fs';
import { access, readFile, readdir, stat, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const RELEASE_DIR = path.join(ROOT, 'release');
const MANIFEST_FILE = path.join(RELEASE_DIR, 'manifest.json');
const CHECKSUMS_FILE = path.join(RELEASE_DIR, 'CHECKSUMS.txt');
const NOTES_FILE = path.join(RELEASE_DIR, 'notes.md');

const SCHEMA = 'sciark-release@1';
const MAX_NOTES_CHARS = 2000;
const MAX_MANIFEST_BYTES = 65536;

const argv = process.argv.slice(2);

function argValue(flag) {
  const index = argv.indexOf(flag);
  if (index === -1) return undefined;
  const value = argv[index + 1];
  if (value === undefined || value.startsWith('--')) {
    throw new Error(`${flag} 缺少参数值。`);
  }
  return value;
}

function usage() {
  return [
    '用法：node scripts/release-manifest.mjs [--check] [--notes <text> | --notes-file <path>]',
    '',
    '默认读取 core/Cargo.toml 与 release/notes.md，写 release/manifest.json 和 release/CHECKSUMS.txt。',
    '--check 只校验已有清单，不写文件。',
  ].join('\n');
}

async function exists(filePath) {
  try {
    await access(filePath);
    return true;
  } catch {
    return false;
  }
}

function sha256File(filePath) {
  return new Promise((resolve, reject) => {
    const hash = createHash('sha256');
    const stream = createReadStream(filePath);
    stream.on('error', reject);
    stream.on('data', (chunk) => hash.update(chunk));
    stream.on('end', () => resolve(hash.digest('hex')));
  });
}

async function loadVersion() {
  const cargo = await readFile(path.join(ROOT, 'core', 'Cargo.toml'), 'utf8');
  const section = cargo.match(/\[workspace\.package\]([\s\S]*?)(?:\n\[|$)/)?.[1] ?? '';
  const version = section.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
  if (!version || !/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) {
    throw new Error('core/Cargo.toml [workspace.package] version 必须是 MAJOR.MINOR.PATCH[-suffix]。');
  }
  return { version, channel: 'stable' };
}

async function readNotes() {
  const inline = argValue('--notes');
  if (inline !== undefined) return inline;

  const notesFileArg = argValue('--notes-file');
  const notesFile = notesFileArg ? path.resolve(ROOT, notesFileArg) : NOTES_FILE;
  if (await exists(notesFile)) {
    return (await readFile(notesFile, 'utf8')).trim();
  }
  return '';
}

function expectedAssets(version) {
  return [
    ['windows', `SciArk-${version}-win-x64.zip`],
    ['windowsInstaller', `SciArk-${version}-win-x64-setup.exe`],
    ['windowsMsi', `SciArk-${version}-win-x64.msi`],
    ['macos', `SciArk-${version}-macos-universal.dmg`],
    ['linux', `SciArk-${version}-linux-x64.AppImage`],
    ['linuxDeb', `SciArk-${version}-linux-x64.deb`],
    ['android', `SciArk-${version}-android.apk`],
  ];
}

async function generatedAtIso() {
  return new Date().toISOString().replace(/\.\d{3}Z$/, 'Z');
}

async function generate() {
  const { version, channel } = await loadVersion();
  const notes = await readNotes();
  const noteLength = [...notes].length;
  if (noteLength > MAX_NOTES_CHARS) {
    throw new Error(`发布说明 ${noteLength} 字符，超过 manifest 允许的 ${MAX_NOTES_CHARS} 字符；请精简 release/notes.md。`);
  }

  const assets = {};
  const ignored = [];
  for (const [platform, fileName] of expectedAssets(version)) {
    const filePath = path.join(RELEASE_DIR, fileName);
    if (!(await exists(filePath))) {
      ignored.push(`${fileName}（不存在，跳过 ${platform}）`);
      continue;
    }
    const info = await stat(filePath);
    assets[platform] = {
      file: fileName,
      bytes: info.size,
      sha256: await sha256File(filePath),
    };
  }

  if (Object.keys(assets).length === 0) {
    throw new Error(`release/ 下没有 SciArk-${version}-* 的任何 zip/tar.gz/apk；先运行 scripts/package-native.ps1。`);
  }

  // 只提示旧版本或未知命名的产物，不把它们写进 assets。
  for (const name of await readdir(RELEASE_DIR)) {
    if (!/^SciArk-.*\.(zip|exe|msi|dmg|AppImage|deb|tar\.gz|apk)$/.test(name)) continue;
    if (Object.values(assets).some((asset) => asset.file === name)) continue;
    ignored.push(`${name}（版本或平台不匹配 ${version}，未纳入清单）`);
  }

  const manifest = {
    schema: SCHEMA,
    version,
    channel,
    generatedAt: await generatedAtIso(),
    notes,
    assets,
  };

  const json = `${JSON.stringify(manifest, null, 2)}\n`;
  const bytes = Buffer.byteLength(json, 'utf8');
  if (bytes > MAX_MANIFEST_BYTES) {
    throw new Error(`manifest ${bytes} 字节，超过协议上限 ${MAX_MANIFEST_BYTES} 字节。`);
  }

  await writeFile(MANIFEST_FILE, json, 'utf8');

  const checksumLines = Object.values(assets)
    .map((asset) => `${asset.sha256}  ${asset.file}`)
    .join('\n');
  await writeFile(CHECKSUMS_FILE, `${checksumLines}\n`, 'utf8');

  console.log(`✓ 写入 release/manifest.json（${bytes} 字节，sciark-release@1，version ${version}，channel ${channel}）`);
  for (const [platform, asset] of Object.entries(assets)) {
    console.log(`  ${platform.padEnd(7)} ${asset.file}  ${asset.bytes} 字节  sha256=${asset.sha256}`);
  }
  if (ignored.length > 0) {
    for (const item of ignored) console.log(`  · 忽略 ${item}`);
  }
  console.log(`✓ 写入 release/CHECKSUMS.txt（${Object.keys(assets).length} 行）`);
}

function validateAsset(platform, asset, version, errors) {
  if (asset === null || typeof asset !== 'object' || Array.isArray(asset)) {
    errors.push(`assets.${platform} 必须是对象。`);
    return;
  }
  if (typeof asset.file !== 'string' || asset.file.length < 1 || asset.file.length > 200) {
    errors.push(`assets.${platform}.file 必须是 1..200 字符的字符串。`);
    return;
  }
  if (asset.file !== path.basename(asset.file) || /[\\/]/.test(asset.file)) {
    errors.push(`assets.${platform}.file 不能包含路径分隔符：${asset.file}`);
  }
  if (!asset.file.startsWith(`SciArk-${version}-`)) {
    errors.push(`assets.${platform}.file 文件名与版本 ${version} 不匹配：${asset.file}`);
  }
  if (!Number.isSafeInteger(asset.bytes) || asset.bytes < 0 || asset.bytes > 1_000_000_000_000) {
    errors.push(`assets.${platform}.bytes 必须是 0..1000000000000 的整数。`);
  }
  if (typeof asset.sha256 !== 'string' || !/^[0-9a-fA-F]{64}$/.test(asset.sha256)) {
    errors.push(`assets.${platform}.sha256 必须是 64 位十六进制。`);
  }
}

async function check() {
  const { version, channel } = await loadVersion();
  if (!(await exists(MANIFEST_FILE))) {
    throw new Error('release/manifest.json 不存在；先运行 node scripts/release-manifest.mjs。');
  }

  const raw = await readFile(MANIFEST_FILE, 'utf8');
  const manifestBytes = Buffer.byteLength(raw, 'utf8');
  const errors = [];

  if (manifestBytes > MAX_MANIFEST_BYTES) {
    errors.push(`manifest ${manifestBytes} 字节，超过 ${MAX_MANIFEST_BYTES} 字节上限。`);
  }

  let manifest;
  try {
    manifest = JSON.parse(raw);
  } catch (error) {
    throw new Error(`manifest.json 不是合法 JSON：${error.message}`);
  }

  if (manifest.schema !== SCHEMA) errors.push(`schema 应为 ${SCHEMA}，实际 ${String(manifest.schema)}。`);
  if (manifest.version !== version) errors.push(`manifest.version=${manifest.version}，core/Cargo.toml=${version}。`);
  if (manifest.channel !== channel) errors.push(`manifest.channel=${manifest.channel}，core/Cargo.toml=${channel}。`);
  if (typeof manifest.generatedAt !== 'string' || Number.isNaN(Date.parse(manifest.generatedAt))) {
    errors.push('generatedAt 不是合法时间戳。');
  }
  if (typeof manifest.notes !== 'string') {
    errors.push('notes 必须是字符串。');
  } else if ([...manifest.notes].length > MAX_NOTES_CHARS) {
    errors.push(`notes ${[...manifest.notes].length} 字符，超过 ${MAX_NOTES_CHARS}。`);
  }

  if (manifest.assets === null || typeof manifest.assets !== 'object' || Array.isArray(manifest.assets)) {
    errors.push('assets 必须是对象。');
  } else if (Object.keys(manifest.assets).length === 0) {
    errors.push('assets 至少要有 1 个平台条目。');
  }

  const knownPlatforms = new Set(['windows', 'windowsInstaller', 'windowsMsi', 'macos', 'linux', 'linuxDeb', 'android']);
  const assets = manifest.assets && typeof manifest.assets === 'object' ? manifest.assets : {};
  for (const [platform, asset] of Object.entries(assets)) {
    if (!knownPlatforms.has(platform)) {
      console.log(`  · 忽略未知平台 assets.${platform}（协议允许，消费端会忽略）`);
      continue;
    }
    validateAsset(platform, asset, version, errors);
    if (errors.length > 0 && typeof asset?.file !== 'string') continue;
    if (typeof asset?.file !== 'string' || typeof asset?.sha256 !== 'string' || !Number.isSafeInteger(asset.bytes)) continue;

    const filePath = path.join(RELEASE_DIR, asset.file);
    if (!(await exists(filePath))) {
      errors.push(`assets.${platform}.file 指向的文件不存在：${asset.file}`);
      continue;
    }
    const info = await stat(filePath);
    if (info.size !== asset.bytes) {
      errors.push(`${asset.file} 字节数不符：manifest=${asset.bytes}，磁盘=${info.size}`);
    }
    const digest = await sha256File(filePath);
    if (digest !== asset.sha256.toLowerCase()) {
      errors.push(`${asset.file} SHA-256 不符：manifest=${asset.sha256}，磁盘=${digest}`);
    }
  }

  // CHECKSUMS.txt 是给人用 sha256sum -c 的第二份记录，必须与 manifest 一致。
  if (await exists(CHECKSUMS_FILE)) {
    const checksumMap = new Map();
    const lines = (await readFile(CHECKSUMS_FILE, 'utf8')).split(/\r?\n/).filter((line) => line.trim() !== '');
    for (const line of lines) {
      const match = line.match(/^([0-9a-fA-F]{64})\s{2}(.+)$/);
      if (!match) {
        errors.push(`CHECKSUMS.txt 行格式不合法：${line}`);
        continue;
      }
      checksumMap.set(match[2], match[1].toLowerCase());
    }
    for (const [platform, asset] of Object.entries(assets)) {
      if (typeof asset?.file !== 'string' || typeof asset?.sha256 !== 'string') continue;
      const checksum = checksumMap.get(asset.file);
      if (!checksum) {
        errors.push(`CHECKSUMS.txt 缺少 assets.${platform}：${asset.file}`);
      } else if (checksum !== asset.sha256.toLowerCase()) {
        errors.push(`CHECKSUMS.txt 与 manifest 的 SHA-256 不一致：${asset.file}`);
      }
    }
  } else {
    console.log('  · 未找到 release/CHECKSUMS.txt（不影响 manifest 校验）。');
  }

  if (errors.length > 0) {
    console.error(`✗ manifest 校验失败（${errors.length} 项）：`);
    for (const error of errors) console.error(`  - ${error}`);
    process.exitCode = 1;
    return;
  }

  const platforms = Object.keys(assets).join(' / ');
  console.log(`✓ manifest 校验通过：sciark-release@1 ${version} ${channel}，平台 ${platforms}，${manifestBytes} 字节。`);
  for (const [platform, asset] of Object.entries(assets)) {
    if (!knownPlatforms.has(platform)) continue;
    console.log(`  ${platform.padEnd(7)} ${asset.file}  ${asset.bytes} 字节  sha256=${asset.sha256}`);
  }
}

async function main() {
  if (argv.includes('--help') || argv.includes('-h')) {
    console.log(usage());
    return;
  }
  if (argv.includes('--check')) {
    await check();
  } else {
    await generate();
  }
}

main().catch((error) => {
  console.error(`✗ ${error.message}`);
  process.exitCode = 1;
});
