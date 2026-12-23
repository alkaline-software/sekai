// The window's one-color icons, written from two tables (docs/design.md, Icons).
//   npm pack kubai-icons@0.31.1, unpacked somewhere, then
//   node scripts/icons/tools.mjs <the unpacked package>
//
// tools.tsv: the icons that are Kubai's (MIT), each under the name the window
// and the toolkit ask for it by, in outline or filled (what a switch wears while
// it is on). own.tsv: the ones Kubai has none of, drawn here in its hand: lines,
// dots and solid shapes on 24 units.
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const STROKE = 1.75;
const from = resolve(process.argv[2] ?? '.');
const out = 'crates/sekai-app/assets/icons';
const rows = (name) => readFileSync(`scripts/icons/${name}`, 'utf8').trim().split('\n').slice(1).map((l) => l.split('\t'));
const load = async (path) => import(pathToFileURL(`${from}/dist/${path}`));
const { lineStill } = await load('line.js');
const kubai = async (name) => (await load(`line/icons/${name}.js`)).default;

mkdirSync(`${out}/on`, { recursive: true });
let n = 0;
for (const [icon, name, variant] of rows('tools.tsv')) {
  writeFileSync(`${out}/${icon}.svg`, lineStill((await kubai(name)).line, { s: STROKE, variant, id: 'i' }) + '\n');
  n++;
}
for (const [icon, lines, dots = '', solid = ''] of rows('own.tsv')) {
  const shapes = [
    solid && `<path d="${solid}" fill="currentColor"/>`,
    lines && `<path d="${lines}" stroke="currentColor" stroke-width="${STROKE}" stroke-linecap="round" stroke-linejoin="round"/>`,
    ...dots.split(' ').filter(Boolean).map((d) => { const [x, y] = d.split(','); return `<circle cx="${x}" cy="${y}" r="1.05" fill="currentColor"/>`; }),
  ];
  writeFileSync(`${out}/${icon}.svg`, `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none">${shapes.filter(Boolean).join('')}</svg>\n`);
  n++;
}
// What a switch wears while it is on.
const on = readFileSync('scripts/icons/on.txt', 'utf8').trim().split('\n');
const table = Object.fromEntries(rows('tools.tsv').map(([icon, name]) => [icon, name]));
for (const icon of on) writeFileSync(`${out}/on/${icon}.svg`, lineStill((await kubai(table[icon])).line, { s: STROKE, variant: 'fill', id: 'i' }) + '\n');
console.log(`${n} icons, ${on.length} of them filled too`);
