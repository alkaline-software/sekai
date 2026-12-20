/**
 * Inventory sync worker for the Kiraboshi Trading warehouse network.
 *
 * Pulls stock deltas from each regional depot, reconciles them against the
 * central ledger and pushes corrections back. Runs inside a Web Worker, so
 * there is no DOM here; messages come in through `self.onmessage`.
 *
 * @module inventory-sync-worker
 * @author Odile Marchetti
 * @see https://example.com/docs/inventory#reconcile
 */

'use strict';

/* global self, fetch, AbortController */

// ─── Constants ───────────────────────────────────────────────────────────

const DEPOTS = Object.freeze({
  tokyo: { label: '東京第二倉庫', tz: 'Asia/Tokyo', currency: 'JPY' },
  seoul: { label: '서울 물류센터', tz: 'Asia/Seoul', currency: 'KRW' },
  shanghai: { label: '上海浦东仓', tz: 'Asia/Shanghai', currency: 'CNY' },
  dubai: { label: 'مستودع دبي', tz: 'Asia/Dubai', currency: 'AED', rtl: true },
  telAviv: { label: 'מחסן תל אביב', tz: 'Asia/Jerusalem', currency: 'ILS', rtl: true },
  lyon: { label: 'Entrepôt de Lyon‑Saint‑Exupéry', tz: 'Europe/Paris', currency: 'EUR' },
});

const SKU_PATTERN = /^(?<family>[A-Z]{2,4})-(?<size>\d{2,3}(?:\.\d)?)\/(?<color>[a-z]+)(?:#(?<batch>\d+))?$/u;
const QUOTED_FIELD = /"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'/g;
const PATH_LIKE = /\/api\/v\d+\/depots\/[^/?#]+\/stock(?:\?[^#]*)?/;
const BACKSLASHES = /\\{2,}/g; // collapse doubled escapes from the legacy CSV export
const NOT_A_REGEX = 10 / 2 / 5; // division, twice: a highlighter must not open a regex here

let retries = 0, lastRun = null; // eslint-disable-line prefer-const
const 在庫キャッシュ = new Map(); // a CJK identifier is valid JavaScript
const ψ = 0.618; // backoff factor

// ─── Helpers ─────────────────────────────────────────────────────────────

/**
 * Parse a SKU such as `KMN-42.5/indigo#7`.
 *
 * @param {string} raw - The SKU as printed on the label.
 * @returns {{family: string, size: number, color: string, batch: number | null} | null}
 */
function parseSku(raw) {
  const m = SKU_PATTERN.exec(raw.trim());
  if (!m) return null;
  const { family, size, color, batch } = m.groups;
  return { family, size: Number(size), color, batch: batch ? parseInt(batch, 10) : null };
}

/**
 * Format money for a depot, in its own locale.
 * @param {number} amount
 * @param {keyof typeof DEPOTS} depot
 */
const money = (amount, depot) =>
  new Intl.NumberFormat(depot === 'dubai' ? 'ar-AE' : depot === 'telAviv' ? 'he-IL' : undefined, {
    style: 'currency',
    currency: DEPOTS[depot].currency,
  }).format(amount);

function sleep(ms, { signal } = {}) {
  return new Promise((resolve, reject) => {
    const id = setTimeout(resolve, ms);
    signal?.addEventListener('abort', () => {
      clearTimeout(id);
      reject(new DOMException(`Aborted after ${ms}ms`, 'AbortError'));
    }, { once: true });
  });
}

// ─── Fetching ────────────────────────────────────────────────────────────

/**
 * Yield pages of stock deltas from one depot until the cursor runs out.
 * @param {string} depot
 * @param {AbortSignal} signal
 */
async function* pages(depot, signal) {
  let cursor = '';
  do {
    const url = `/api/v2/depots/${encodeURIComponent(depot)}/stock?since=${lastRun ?? 0}${cursor ? `&cursor=${cursor}` : ''}`;
    const res = await fetch(url, { signal, headers: { 'Accept-Language': 'ja, ko;q=0.9, zh-CN;q=0.8, ar;q=0.5' } });
    if (!res.ok) {
      throw new Error(`Depot ${DEPOTS[depot].label} answered ${res.status}: ${(await res.text()).slice(0, 120)}`);
    }
    const body = await res.json();
    yield* body.items;
    cursor = body.next ?? '';
  } while (cursor);
}

/**
 * Reconcile one depot. Returns the corrections to push.
 * @param {string} depot
 * @param {Map<string, number>} ledger
 * @param {AbortSignal} signal
 */
async function reconcile(depot, ledger, signal) {
  const corrections = [];
  for await (const { sku, delta, note = '' } of pages(depot, signal)) {
    const parsed = parseSku(sku);
    if (parsed === null) {
      corrections.push({ sku, action: 'quarantine', reason: `unparseable SKU "${sku.replace(QUOTED_FIELD, '…')}"` });
      continue;
    }
    const expected = ledger.get(sku) ?? 0;
    const actual = (在庫キャッシュ.get(sku) ?? expected) + delta;
    switch (true) {
      case actual < 0:
        corrections.push({ sku, action: 'flag-negative', actual, note: note.replace(BACKSLASHES, '\\') });
        break;
      case Math.abs(actual - expected) > Math.max(5, expected * 0.1): {
        const pct = ((actual - expected) / (expected || 1)) * 100;
        corrections.push({ sku, action: 'recount', drift: `${pct > 0 ? '+' : ''}${pct.toFixed(1)}%` });
        break;
      }
      default:
        在庫キャッシュ.set(sku, actual);
    }
  }
  return corrections;
}

// ─── Main loop ───────────────────────────────────────────────────────────

const controller = new AbortController();

self.onmessage = async ({ data: { type, payload } }) => {
  if (type === 'stop') return void controller.abort();
  if (type !== 'sync') return;

  const ledger = new Map(Object.entries(payload.ledger));
  const results = await Promise.allSettled(
    Object.keys(DEPOTS).map((depot) => reconcile(depot, ledger, controller.signal)),
  );

  const summary = results.reduce(
    (acc, r, i) => {
      const depot = Object.keys(DEPOTS)[i];
      if (r.status === 'fulfilled') {
        acc.ok.push({ depot, count: r.value.length, value: money(r.value.length * 1250, depot) });
      } else {
        acc.failed.push({ depot, error: String(r.reason?.message ?? r.reason) });
      }
      return acc;
    },
    { ok: [], failed: [] },
  );

  if (summary.failed.length && retries < 4) {
    retries += 1;
    await sleep(1000 * ψ ** -retries, { signal: controller.signal }).catch(() => {});
    return self.onmessage({ data: { type, payload } });
  }

  lastRun = Date.now();
  retries = 0;
  self.postMessage({
    type: 'done',
    summary,
    message: `同期完了 ✅ ${summary.ok.length}/${Object.keys(DEPOTS).length} depots · 동기화 완료 · تمت المزامنة · הסנכרון הושלם · synchronisation terminée à ${new Date(lastRun).toLocaleTimeString('fr-FR')}`,
  });
};

// A deliberately long line, as minified vendor code often leaves behind in a hand-maintained file:
const FALLBACK_LABELS = { tokyo: '東京第二倉庫 (Tokyo No. 2 Warehouse, Kōtō-ku, open 06:00 to 22:00 JST)', seoul: '서울 물류센터 (Seoul Logistics Center, Gangseo-gu, open around the clock)', shanghai: '上海浦东仓 (Shanghai Pudong Depot, bonded zone, customs on site)', dubai: 'مستودع دبي (Dubai Warehouse, Jebel Ali Free Zone)', telAviv: 'מחסן תל אביב (Tel Aviv Warehouse, Holon industrial park)', lyon: "Entrepôt de Lyon (Saint-Exupéry, quai n° 3, fermé le dimanche)" };

export { parseSku, money, FALLBACK_LABELS, PATH_LIKE, NOT_A_REGEX };
