#!/usr/bin/env node
// @ts-check
/**
 * markdown-slug-plugin.mjs
 *
 * A small plugin for a static site generator: it walks a markdown tree,
 * gives every heading a stable slug (CJK kept as is, Latin folded to ASCII),
 * builds a table of contents and writes a search index.
 *
 * Usage:
 *   node markdown-slug-plugin.mjs ./content --out ./public/search.json
 */

import { readFile, writeFile, readdir } from 'node:fs/promises';
import { join, extname, relative } from 'node:path';
import { parseArgs } from 'node:util';
import { createHash } from 'node:crypto';

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    out: { type: 'string', short: 'o', default: 'search.json' },
    'max-depth': { type: 'string', default: '3' },
    verbose: { type: 'boolean', short: 'v', default: false },
  },
});

const ROOT = positionals[0] ?? '.';
const MAX_DEPTH = Number(values['max-depth']);

/** Headings: ATX only, with an optional `{#custom-id}` at the end. */
const HEADING = /^(#{1,6})[ \t]+(.+?)(?:[ \t]+\{#([\w-]+)\})?[ \t]*#*[ \t]*$/gm;
/** Fenced code, so headings inside code are skipped. Backticks or tildes. */
const FENCE = /^(`{3,}|~{3,})[^\n]*\n[\s\S]*?^\1[ \t]*$/gm;
/** Inline markup to strip from a heading before slugging. */
const INLINE = /(\*\*|__|\*|_|`|~~)(.+?)\1|\[([^\]]+)\]\([^)]*\)|<\/?[a-z][^>]*>/gi;
const HAN_KANA_HANGUL = /[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}]/u;

/**
 * Make a slug. "Café au lait" becomes "cafe-au-lait"; "東京の天気" stays "東京の天気";
 * "مرحبا بالعالم" keeps its letters; "Why `async`?" becomes "why-async".
 *
 * @param {string} text
 * @param {Set<string>} taken
 * @returns {string}
 */
export function slugify(text, taken) {
  let base = text
    .replace(INLINE, (_, _m, a, b) => a ?? b ?? '')
    .normalize('NFKD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s-]/gu, '')
    .trim()
    .replace(/\s+/g, HAN_KANA_HANGUL.test(text) ? '' : '-');
  if (!base) base = 'section-' + createHash('sha1').update(text).digest('hex').slice(0, 6);
  let slug = base;
  for (let n = 1; taken.has(slug); n++) slug = `${base}-${n}`;
  taken.add(slug);
  return slug;
}

/**
 * @typedef {{ depth: number, text: string, slug: string }} Heading
 * @typedef {{ path: string, title: string, headings: Heading[], words: number }} Page
 */

/** @param {string} dir @returns {AsyncGenerator<string>} */
async function* walk(dir) {
  for (const entry of await readdir(dir, { withFileTypes: true })) {
    if (entry.name.startsWith('.') || entry.name === 'node_modules') continue;
    const full = join(dir, entry.name);
    if (entry.isDirectory()) yield* walk(full);
    else if (['.md', '.markdown', '.qmd'].includes(extname(entry.name))) yield full;
  }
}

/** @param {string} file @returns {Promise<Page>} */
async function readPage(file) {
  const source = await readFile(file, 'utf8');
  const frontMatter = source.match(/^---\r?\n([\s\S]*?)\r?\n---/);
  const title = frontMatter?.[1].match(/^title:\s*(['"]?)(.*)\1\s*$/m)?.[2] ?? relative(ROOT, file);
  const body = source.slice(frontMatter?.[0].length ?? 0).replace(FENCE, '');
  const taken = new Set();
  /** @type {Heading[]} */
  const headings = [];
  for (const [, hashes, text, custom] of body.matchAll(HEADING)) {
    if (hashes.length > MAX_DEPTH) continue;
    headings.push({ depth: hashes.length, text, slug: custom ?? slugify(text, taken) });
  }
  const words = body.split(/\s+/u).filter(Boolean).length
    + [...body.matchAll(/\p{Script=Han}|\p{Script=Hiragana}|\p{Script=Katakana}/gu)].length;
  return { path: relative(ROOT, file).replaceAll('\\', '/'), title, headings, words };
}

/**
 * Render a nested table of contents as HTML.
 * @param {Heading[]} headings
 */
export function toc(headings) {
  let html = '<nav class="toc" aria-label="Contents">\n';
  let depth = 0;
  for (const h of headings) {
    while (depth < h.depth) { html += `${'  '.repeat(depth)}<ol>\n`; depth++; }
    while (depth > h.depth) { depth--; html += `${'  '.repeat(depth)}</ol>\n`; }
    html += `${'  '.repeat(depth)}<li><a href="#${encodeURIComponent(h.slug)}">${h.text.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`)}</a></li>\n`;
  }
  while (depth-- > 0) html += `${'  '.repeat(depth)}</ol>\n`;
  return html + '</nav>';
}

// Top-level await: valid in an ES module, a syntax error in a script.
const pages = [];
for await (const file of walk(ROOT)) {
  pages.push(await readPage(file));
  if (values.verbose) console.error(`\x1b[2m·\x1b[0m ${file}`);
}

pages.sort((a, b) => a.path.localeCompare(b.path, ['ja', 'ko', 'zh', 'en'], { numeric: true }));

const index = {
  generated: new Date().toISOString(),
  pages: pages.map(({ headings, ...rest }) => ({ ...rest, toc: toc(headings), anchors: headings.map((h) => h.slug) })),
};

await writeFile(values.out, JSON.stringify(index, null, 2) + '\n');
console.log(String.raw`Wrote ${pages.length} pages to ${values.out} (C:\no\escapes\here) 📚`);

// Self-test when run with --verbose; each pair is [input, expected].
if (values.verbose) {
  const cases = [
    ['Café au lait', 'cafe-au-lait'],
    ['東京の天気', '東京の天気'],
    ['한국어 제목', '한국어제목'],
    ['Why `async`?', 'why-async'],
    ['**Bold** and [a link](https://example.com/a_(b))', 'bold-and-a-link'],
    ['Über straße', 'uber-straße'],
    ['مرحبا بالعالم', 'مرحبا-بالعالم'],
  ];
  for (const [input, want] of cases) {
    const got = slugify(input, new Set());
    console.log(`${got === want ? '✓' : '✗'} ${JSON.stringify(input)} → ${got}${got === want ? '' : ` (wanted ${want})`}`);
  }
}
