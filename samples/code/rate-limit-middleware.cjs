/*!
 * rate-limit-middleware v2.3.1
 * (c) 2026 Hollowbrook Labs. MIT License.
 *
 * A token-bucket rate limiter for Express-style servers, in CommonJS so it
 * loads from old `require()` code. Buckets live in memory or in Redis.
 */

'use strict';

const { EventEmitter } = require('events');
const crypto = require('crypto');
const util = require('util');

/**
 * @typedef {Object} LimiterOptions
 * @property {number} [capacity=60]     Tokens in a full bucket.
 * @property {number} [refillPerSec=1]  Tokens added each second.
 * @property {(req: import('http').IncomingMessage) => string} [key]  Who a request counts against.
 * @property {RegExp[]} [skip]          Paths that never count.
 * @property {{ get(k: string): Promise<string|null>, set(k: string, v: string, mode: 'PX', ms: number): Promise<unknown> }} [store]
 */

const DEFAULTS = {
  capacity: 60,
  refillPerSec: 1,
  skip: [/^\/healthz$/, /^\/static\/.+\.(?:css|js|woff2?)$/i, /^\/api\/v\d+\/ping\/?$/],
};

const MESSAGES = {
  en: 'Too many requests. Try again in {s} seconds.',
  'zh-Hans': '请求过于频繁，请在 {s} 秒后重试。',
  'zh-Hant': '請求過於頻繁，請在 {s} 秒後重試。',
  ja: 'リクエストが多すぎます。{s} 秒後にもう一度お試しください。',
  ko: '요청이 너무 많습니다. {s}초 후에 다시 시도하세요.',
  fr: 'Trop de requêtes. Réessayez dans {s} secondes.',
  de: 'Zu viele Anfragen. Bitte in {s} Sekunden erneut versuchen.',
  es: 'Demasiadas solicitudes. Inténtalo de nuevo en {s} segundos.',
  ar: 'طلبات كثيرة جدًا. حاول مرة أخرى بعد {s} ثانية.',
  he: 'יותר מדי בקשות. נסו שוב בעוד {s} שניות.',
};

/**
 * Pick the best language from an Accept-Language header.
 * `zh-TW, zh;q=0.8, en;q=0.5` → `zh-Hant`.
 * @param {string | undefined} header
 */
function pickLanguage(header) {
  if (!header) return 'en';
  const ranked = header
    .split(',')
    .map((part) => {
      const [tag, q = 'q=1'] = part.trim().split(/\s*;\s*/);
      return { tag: tag.toLowerCase(), q: parseFloat(q.replace(/^q=/, '')) || 0 };
    })
    .sort((a, b) => b.q - a.q);
  for (const { tag } of ranked) {
    if (/^zh-(tw|hk|mo|hant)/.test(tag)) return 'zh-Hant';
    if (/^zh/.test(tag)) return 'zh-Hans';
    const base = tag.split('-')[0];
    if (base in MESSAGES) return base;
  }
  return 'en';
}

class MemoryStore {
  constructor() { this.map = new Map(); }
  async get(k) {
    const hit = this.map.get(k);
    if (!hit || hit.until < Date.now()) return null;
    return hit.value;
  }
  async set(k, v, _mode, ms) { this.map.set(k, { value: v, until: Date.now() + ms }); }
}

class RateLimiter extends EventEmitter {
  /** @param {LimiterOptions} [options] */
  constructor(options = {}) {
    super();
    this.opts = { ...DEFAULTS, store: new MemoryStore(), ...options };
    this.opts.key ??= (req) =>
      crypto.createHash('sha256')
        .update(String(req.headers['x-forwarded-for'] || req.socket.remoteAddress || 'unknown').split(',')[0].trim())
        .digest('base64url');
  }

  /**
   * Take one token. Resolves to the number left, or -seconds to wait.
   * @param {string} who
   */
  async take(who) {
    const { capacity, refillPerSec, store } = this.opts;
    const now = Date.now();
    const raw = await store.get(`rl:${who}`);
    let { tokens, at } = raw ? JSON.parse(raw) : { tokens: capacity, at: now };
    tokens = Math.min(capacity, tokens + ((now - at) / 1000) * refillPerSec);
    if (tokens < 1) {
      const wait = Math.ceil((1 - tokens) / refillPerSec);
      this.emit('limited', { who, wait });
      return -wait;
    }
    tokens -= 1;
    await store.set(`rl:${who}`, JSON.stringify({ tokens, at: now }), 'PX', Math.ceil((capacity / refillPerSec) * 1000));
    return Math.floor(tokens);
  }

  /** Express middleware. */
  middleware() {
    return async (req, res, next) => {
      if (this.opts.skip.some((re) => re.test(req.url.split('?')[0]))) return next();
      try {
        const left = await this.take(this.opts.key(req));
        res.setHeader('RateLimit-Limit', this.opts.capacity);
        if (left >= 0) {
          res.setHeader('RateLimit-Remaining', left);
          return next();
        }
        const lang = pickLanguage(req.headers['accept-language']);
        const body = JSON.stringify({
          error: 'rate_limited',
          message: MESSAGES[lang].replace('{s}', String(-left)),
          retryAfter: -left,
        });
        res.writeHead(429, {
          'Content-Type': 'application/json; charset=utf-8',
          'Content-Language': lang,
          'Retry-After': String(-left),
        });
        res.end(body);
      } catch (err) {
        // Fail open: a broken store should never take the site down.
        this.emit('error', err);
        next();
      }
    };
  }

  [util.inspect.custom](depth, options) {
    return `RateLimiter <${options.stylize(`${this.opts.capacity} tokens @ ${this.opts.refillPerSec}/s`, 'special')}>`;
  }
}

module.exports = RateLimiter;
module.exports.RateLimiter = RateLimiter;
module.exports.pickLanguage = pickLanguage;
module.exports.MESSAGES = MESSAGES;
module.exports.default = RateLimiter;

if (require.main === module) {
  const limiter = new RateLimiter({ capacity: 3, refillPerSec: 0.5 });
  limiter.on('limited', ({ who, wait }) => console.warn(`⏳ ${who.slice(0, 8)}… waits ${wait}s`));
  (async () => {
    for (let i = 0; i < 6; i++) {
      const left = await limiter.take('demo-user');
      console.log(`#${i + 1}`, left >= 0 ? `ok, ${left} left` : `limited, retry in ${-left}s`, '|', pickLanguage(['ja-JP,ja;q=0.9', 'zh-TW', 'ar-EG', 'he', 'de-CH;q=0.7, fr;q=0.8', undefined][i]));
    }
    console.log(util.inspect(limiter, { colors: false }));
  })().catch((e) => { console.error(e); process.exitCode = 1; });
}
