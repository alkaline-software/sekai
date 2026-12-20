/**
 * legacy-config-bridge.cts
 *
 * A CommonJS TypeScript module (the `.cts` extension makes `tsc` emit `.cjs`).
 * It reads the old INI-style `app.conf`, maps it onto the new typed config,
 * and warns about every key that moved. Uses `import x = require()` and
 * `export =`, which only CommonJS TypeScript allows.
 */

import fs = require('fs');
import path = require('path');
import type { Stats } from 'fs';

namespace Legacy {
  export interface Section {
    readonly name: string;
    readonly entries: ReadonlyMap<string, string>;
    readonly line: number;
  }

  export const enum Severity {
    Info = 1 << 0,
    Moved = 1 << 1,
    Removed = 1 << 2,
    Fatal = Severity.Moved | Severity.Removed,
  }
}

interface ModernConfig {
  server: { host: string; port: number; tls: { cert: string; key: string } | false };
  storage: { root: string; quotaGb: number; mirrors: readonly string[] };
  ui: { locale: string; theme: 'light' | 'dark' | 'system'; greeting: string };
}

type Setter = (cfg: ModernConfig, value: string) => void;

/** Old `section.key` → setter on the new config. */
const MOVES: Readonly<Record<string, [Setter, Legacy.Severity, string?]>> = {
  'http.bind': [(c, v) => { const [h, p] = v.split(':'); c.server.host = h!; c.server.port = Number(p ?? 80); }, Legacy.Severity.Moved, 'server.host + server.port'],
  'http.ssl_cert': [(c, v) => { c.server.tls = { cert: v, key: c.server.tls ? c.server.tls.key : '' }; }, Legacy.Severity.Moved],
  'http.ssl_key': [(c, v) => { c.server.tls = { cert: c.server.tls ? c.server.tls.cert : '', key: v }; }, Legacy.Severity.Moved],
  'disk.path': [(c, v) => { c.storage.root = path.resolve(v.replace(/^~(?=$|[\\/])/, process.env.HOME ?? '')); }, Legacy.Severity.Moved],
  'disk.quota': [(c, v) => { c.storage.quotaGb = parseSize(v) / 2 ** 30; }, Legacy.Severity.Moved],
  'disk.mirror[]': [(c, v) => { c.storage = { ...c.storage, mirrors: [...c.storage.mirrors, v] }; }, Legacy.Severity.Info],
  'ui.lang': [(c, v) => { c.ui.locale = v.replace('_', '-'); }, Legacy.Severity.Moved, 'ui.locale'],
  'ui.motd': [(c, v) => { c.ui.greeting = unescapeIni(v); }, Legacy.Severity.Moved, 'ui.greeting'],
  'ui.skin': [() => {}, Legacy.Severity.Removed],
};

/** `10G`, `512 MiB`, `1.5T` → bytes. */
function parseSize(text: string): number {
  const m = /^\s*(\d+(?:\.\d+)?)\s*([KMGT])?(i?B)?\s*$/i.exec(text);
  if (!m) throw new SyntaxError(`Not a size: "${text}"`);
  const power = ' KMGT'.indexOf((m[2] ?? ' ').toUpperCase());
  return Math.round(parseFloat(m[1]!) * 1024 ** power);
}

/** INI escapes: \n, \t, \\, \", \uXXXX, and a trailing backslash joins lines. */
function unescapeIni(raw: string): string {
  return raw
    .replace(/^"(.*)"$/s, '$1')
    .replace(/\\(u[0-9a-fA-F]{4}|[nt"\\;#])/g, (_: string, e: string) =>
      e[0] === 'u' ? String.fromCharCode(parseInt(e.slice(1), 16)) : ({ n: '\n', t: '\t' } as Record<string, string>)[e] ?? e);
}

function* sections(text: string): Generator<Legacy.Section, void, unknown> {
  let current: { name: string; entries: Map<string, string>; line: number } = { name: '', entries: new Map(), line: 0 };
  const lines = text.replace(/\\\r?\n\s*/g, '').split(/\r?\n/);
  for (const [i, line] of lines.entries()) {
    const trimmed = line.trim();
    if (trimmed === '' || /^[;#]/.test(trimmed)) continue;
    const header = /^\[([^\]]+)\]$/.exec(trimmed);
    if (header) {
      if (current.entries.size) yield current;
      current = { name: header[1]!.trim().toLowerCase(), entries: new Map(), line: i + 1 };
      continue;
    }
    const eq = trimmed.indexOf('=');
    if (eq < 0) throw new SyntaxError(`app.conf:${i + 1}: expected key = value, got ${JSON.stringify(trimmed)}`);
    let key = trimmed.slice(0, eq).trim();
    if (key.endsWith('[]')) key = `${key}#${current.entries.size}`;
    current.entries.set(key, trimmed.slice(eq + 1).replace(/\s+[;#].*$/, '').trim());
  }
  if (current.entries.size) yield current;
}

class ConfigBridge {
  static readonly DEFAULTS: ModernConfig = {
    server: { host: '127.0.0.1', port: 8080, tls: false },
    storage: { root: './data', quotaGb: 10, mirrors: [] },
    ui: { locale: 'en-US', theme: 'system', greeting: 'Welcome! ようこそ！환영합니다！欢迎！أهلاً وسهلاً! ברוכים הבאים!' },
  };

  readonly warnings: Array<{ key: string; severity: Legacy.Severity; hint?: string }> = [];

  constructor(private readonly file: string) {}

  load(): ModernConfig {
    const stat: Stats = fs.statSync(this.file);
    if (stat.size > 1 << 20) throw new RangeError(`${this.file} is larger than 1 MiB; refusing to parse`);
    const cfg = structuredClone(ConfigBridge.DEFAULTS) as ModernConfig;
    for (const section of sections(fs.readFileSync(this.file, 'utf8'))) {
      for (const [rawKey, value] of section.entries) {
        const key = `${section.name}.${rawKey.replace(/#\d+$/, '')}`;
        const move = MOVES[key];
        if (!move) {
          this.warnings.push({ key, severity: Legacy.Severity.Info, hint: 'unknown key, ignored' });
          continue;
        }
        const [set, severity, hint] = move;
        set(cfg, value);
        if (severity & Legacy.Severity.Fatal) this.warnings.push({ key, severity, ...(hint ? { hint } : {}) });
      }
    }
    return cfg;
  }
}

export = ConfigBridge;
