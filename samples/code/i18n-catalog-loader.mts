/**
 * i18n-catalog-loader.mts: loads message catalogs as ES modules, with ICU
 * plural rules and typed keys. The `.mts` extension forces ESM output.
 */

import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import catalogSchema from './catalog-schema.json' with { type: 'json' };

export const LOCALES = ['en', 'zh-Hans', 'zh-Hant', 'ja', 'ko', 'fr', 'de', 'es', 'ar', 'he'] as const;
export type Locale = (typeof LOCALES)[number];
export type Rtl = Extract<Locale, 'ar' | 'he'>;

/** Split `a.b.c` into a tuple type: `['a', 'b', 'c']`. */
type Split<S extends string, D extends string = '.'> =
  S extends `${infer Head}${D}${infer Tail}` ? [Head, ...Split<Tail, D>] : [S];

/** Every dotted path into a nested object whose leaves are strings. */
type Paths<T, Prefix extends string = ''> = {
  [K in keyof T & string]: T[K] extends string
    ? `${Prefix}${K}`
    : Paths<T[K], `${Prefix}${K}.`>;
}[keyof T & string];

/** Pull `{name}` placeholders out of a message type; plural branches such as `{# items}` are skipped. */
type Params<S extends string> =
  S extends `${string}{${infer P}}${infer Rest}`
    ? (P extends `${infer Name},${string}` ? Name : P extends `${string} ${string}` | `#${string}` ? never : P) | Params<Rest>
    : never;

const en = {
  inbox: {
    title: 'Inbox',
    unread: '{count, plural, =0 {No unread messages} one {# unread message} other {# unread messages}}',
    from: 'From {sender} at {time}',
  },
  errors: {
    offline: "You're offline. We'll retry when you're back.",
    quota: 'Storage is {percent}% full',
  },
} as const;

export type Catalog = typeof en;
export type Key = Paths<Catalog>;

type Lookup<T, P extends unknown[]> = P extends [infer H extends keyof T, ...infer R] ? Lookup<T[H], R> : T;
type MessageAt<K extends Key> = Lookup<Catalog, Split<K>>;

const translations: Record<Exclude<Locale, 'en'>, Partial<Record<Key, string>>> = {
  'zh-Hans': { 'inbox.title': '收件箱', 'inbox.unread': '{count, plural, =0 {没有未读邮件} other {# 封未读邮件}}', 'errors.offline': '你已离线，恢复联网后会自动重试。' },
  'zh-Hant': { 'inbox.title': '收件匣', 'inbox.unread': '{count, plural, =0 {沒有未讀郵件} other {# 封未讀郵件}}' },
  ja: { 'inbox.title': '受信トレイ', 'inbox.unread': '{count, plural, =0 {未読メッセージはありません} other {未読 # 件}}', 'inbox.from': '{time}、{sender} さんから' },
  ko: { 'inbox.title': '받은편지함', 'inbox.unread': '{count, plural, =0 {읽지 않은 메시지 없음} other {읽지 않은 메시지 #개}}' },
  fr: { 'inbox.title': 'Boîte de réception', 'errors.quota': 'L’espace de stockage est plein à {percent} %' },
  de: { 'inbox.title': 'Posteingang', 'errors.offline': 'Du bist offline. Wir versuchen es erneut, sobald du zurück bist.' },
  es: { 'inbox.title': 'Bandeja de entrada', 'inbox.unread': '{count, plural, =0 {Ningún mensaje sin leer} one {# mensaje sin leer} other {# mensajes sin leer}}' },
  ar: { 'inbox.title': 'البريد الوارد', 'inbox.unread': '{count, plural, zero {لا توجد رسائل} one {رسالة واحدة} two {رسالتان} few {# رسائل} many {# رسالة} other {# رسالة}}' },
  he: { 'inbox.title': 'דואר נכנס', 'inbox.from': 'מאת {sender} בשעה {time}' },
};

// ICU subset: `{name}` and `{name, plural, ...}` with nested braces.
const PLURAL = /\{(\w+),\s*plural,\s*((?:[^{}]|\{[^{}]*\})*)\}/g;
const BRANCH = /(=\d+|zero|one|two|few|many|other)\s*\{([^{}]*)\}/g;

/**
 * Format one message. Type checking makes `t('inbox.from', { sender })`
 * fail without `time`.
 */
export function t<K extends Key>(
  locale: Locale,
  key: K,
  ...[params]: Params<MessageAt<K> & string> extends never ? [] : [Record<Params<MessageAt<K> & string>, string | number>]
): string {
  const source = (locale === 'en' ? undefined : translations[locale][key]) ?? (key.split('.').reduce<any>((o, k) => o[k], en) as string);
  const values = (params ?? {}) as Record<string, string | number>;
  const rules = new Intl.PluralRules(locale);
  return source
    .replace(PLURAL, (_, name: string, body: string) => {
      const n = Number(values[name]);
      const branches = new Map([...body.matchAll(BRANCH)].map(([, sel, text]) => [sel!, text!]));
      const text = branches.get(`=${n}`) ?? branches.get(rules.select(n)) ?? branches.get('other') ?? '';
      return text.replaceAll('#', new Intl.NumberFormat(locale).format(n));
    })
    .replace(/\{(\w+)\}/g, (_, name: string) => String(values[name] ?? `{${name}}`));
}

export const isRtl = (l: Locale): l is Rtl => l === 'ar' || l === 'he';

/** Load overrides from disk next to this module, if any. */
export async function loadOverrides(locale: Locale): Promise<void> {
  const file = fileURLToPath(new URL(`./locales/${locale}.json`, import.meta.url));
  try {
    const json = JSON.parse(await readFile(file, 'utf8')) as Record<string, string>;
    if (locale !== 'en') Object.assign(translations[locale], json);
  } catch (e: unknown) {
    if ((e as NodeJS.ErrnoException).code !== 'ENOENT') throw e;
  }
}

if (import.meta.url === `file://${process.argv[1]}`) {
  console.log(`schema v${(catalogSchema as { version: string }).version}`);
  for (const locale of LOCALES) {
    const dir = isRtl(locale) ? '\u200F' : '\u200E';
    console.log(locale.padEnd(8), dir + t(locale, 'inbox.title'), '·', t(locale, 'inbox.unread', { count: 3 }));
  }
  // @ts-expect-error: `time` is missing
  t('en', 'inbox.from', { sender: 'Nadia Okafor' });
}
