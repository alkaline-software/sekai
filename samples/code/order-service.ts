/**
 * Order service for the Sakuragi Market storefront.
 *
 * Exercises for a highlighter and an editor: nested generics, conditional and
 * mapped types, template literal types, decorators, SQL in a tagged template,
 * async generators, overloads, `satisfies`, and strings in several scripts.
 *
 * @packageDocumentation
 */

import type { Pool, PoolClient } from 'pg';

// ─── Types ──────────────────────────────────────────────────────────────

export type Currency = 'JPY' | 'KRW' | 'CNY' | 'TWD' | 'EUR' | 'USD' | 'ILS' | 'SAR';
export type OrderStatus = 'draft' | 'placed' | 'paid' | 'shipped' | 'delivered' | 'cancelled';

/** `order.placed`, `order.paid`, … one event name per status. */
export type OrderEvent = `order.${Exclude<OrderStatus, 'draft'>}`;

type Brand<T, B extends string> = T & { readonly __brand: B };
export type OrderId = Brand<string, 'OrderId'>;
export type Cents = Brand<number, 'Cents'>;

export interface LineItem<TMeta extends Record<string, unknown> = {}> {
  sku: string;
  title: Record<'en' | 'ja' | 'ko' | 'zh-Hans' | 'zh-Hant', string>;
  quantity: number;
  unitPrice: Cents;
  meta?: TMeta;
}

export interface Order<TItems extends readonly LineItem[] = LineItem[]> {
  id: OrderId;
  status: OrderStatus;
  currency: Currency;
  items: TItems;
  placedAt?: Date;
  shippingAddress: Readonly<{ name: string; lines: string[]; country: string }>;
}

/** Deep readonly, distributing over arrays and maps. */
export type DeepReadonly<T> =
  T extends (...args: any[]) => unknown ? T
  : T extends Map<infer K, infer V> ? ReadonlyMap<DeepReadonly<K>, DeepReadonly<V>>
  : T extends ReadonlyArray<infer U> ? ReadonlyArray<DeepReadonly<U>>
  : T extends object ? { readonly [P in keyof T]: DeepReadonly<T[P]> }
  : T;

/** Event payloads keyed by event name, so `emit` is checked. */
type Payloads = {
  [E in OrderEvent]: E extends 'order.cancelled'
    ? { id: OrderId; reason: string }
    : { id: OrderId; at: Date };
};

type Handler<E extends OrderEvent> = (payload: Payloads[E]) => void | Promise<void>;

// ─── SQL tag ────────────────────────────────────────────────────────────

interface Query { text: string; values: unknown[] }

/** Tagged template that turns `${x}` into `$1`, `$2`, … placeholders. */
function sql(strings: TemplateStringsArray, ...values: unknown[]): Query {
  return {
    text: strings.reduce((acc, s, i) => acc + s + (i < values.length ? `$${i + 1}` : ''), ''),
    values,
  };
}

// ─── Decorators (TC39 stage 3) ──────────────────────────────────────────

function logged<This, Args extends unknown[], R>(
  target: (this: This, ...args: Args) => R,
  context: ClassMethodDecoratorContext<This, (this: This, ...args: Args) => R>,
) {
  const name = String(context.name);
  return function (this: This, ...args: Args): R {
    const started = performance.now();
    const result = target.apply(this, args);
    if (result instanceof Promise) {
      return result.finally(() => console.debug(`[order-service] ${name} took ${(performance.now() - started).toFixed(1)}ms`)) as R;
    }
    return result;
  };
}

function retry(times: number) {
  return function <T extends (...args: any[]) => Promise<any>>(target: T, _ctx: ClassMethodDecoratorContext): T {
    return async function (this: unknown, ...args: Parameters<T>) {
      let lastError: unknown;
      for (let attempt = 0; attempt <= times; attempt++) {
        try { return await target.apply(this, args); } catch (e) { lastError = e; }
      }
      throw lastError;
    } as T;
  };
}

// ─── Service ────────────────────────────────────────────────────────────

const STATUS_LABELS = {
  placed: { en: 'Placed', ja: '注文済み', ko: '주문 완료', 'zh-Hans': '已下单', ar: 'تم الطلب', he: 'ההזמנה בוצעה' },
  shipped: { en: 'Shipped 🚚', ja: '発送済み', ko: '배송 중', 'zh-Hans': '已发货', ar: 'تم الشحن', he: 'נשלח' },
} as const satisfies Partial<Record<OrderStatus, Record<string, string>>>;

export class OrderService {
  readonly #handlers = new Map<OrderEvent, Set<Handler<any>>>();

  constructor(private readonly pool: Pool, private readonly taxRate = 0.1) {}

  on<E extends OrderEvent>(event: E, handler: Handler<E>): () => void {
    const set = this.#handlers.get(event) ?? new Set();
    set.add(handler);
    this.#handlers.set(event, set);
    return () => void set.delete(handler);
  }

  private async emit<E extends OrderEvent>(event: E, payload: Payloads[E]): Promise<void> {
    await Promise.all([...(this.#handlers.get(event) ?? [])].map((h) => h(payload)));
  }

  total(order: Pick<Order, 'items'>): Cents;
  total(order: Pick<Order, 'items'>, opts: { withTax: true }): { net: Cents; tax: Cents; gross: Cents };
  total(order: Pick<Order, 'items'>, opts?: { withTax: true }) {
    const net = order.items.reduce((sum, { quantity, unitPrice }) => sum + quantity * unitPrice, 0) as Cents;
    if (!opts) return net;
    const tax = Math.round(net * this.taxRate) as Cents;
    return { net, tax, gross: (net + tax) as Cents };
  }

  @logged
  @retry(2)
  async place(order: Order): Promise<Order> {
    const client: PoolClient = await this.pool.connect();
    try {
      await client.query('BEGIN');
      const { text, values } = sql`
        INSERT INTO orders (id, status, currency, items, shipping_address, placed_at)
        VALUES (${order.id}, 'placed', ${order.currency}, ${JSON.stringify(order.items)}::jsonb, ${order.shippingAddress}, now())
        ON CONFLICT (id) DO UPDATE SET status = EXCLUDED.status
        WHERE orders.status = 'draft' AND orders.items @> '[{"sku": "GIFT-WRAP"}]'::jsonb IS NOT TRUE
        RETURNING placed_at`;
      const { rows } = await client.query<{ placed_at: Date }>(text, values);
      await client.query('COMMIT');
      const placed = { ...order, status: 'placed' as const, placedAt: rows[0]!.placed_at };
      await this.emit('order.placed', { id: order.id, at: placed.placedAt });
      return placed;
    } catch (err) {
      await client.query('ROLLBACK');
      throw new Error(`Could not place order ${order.id}: ${(err as Error).message}`, { cause: err });
    } finally {
      client.release();
    }
  }

  /** Stream every order of a customer, a page at a time, newest first. */
  async *history(customerId: string, pageSize = 50): AsyncGenerator<DeepReadonly<Order>, void, undefined> {
    for (let offset = 0; ; offset += pageSize) {
      const { text, values } = sql`SELECT * FROM orders WHERE customer_id = ${customerId} ORDER BY placed_at DESC LIMIT ${pageSize} OFFSET ${offset}`;
      const { rows } = await this.pool.query<Order>(text, values);
      if (rows.length === 0) return;
      yield* rows;
    }
  }

  label(status: keyof typeof STATUS_LABELS, locale: keyof (typeof STATUS_LABELS)['placed']): string {
    return STATUS_LABELS[status][locale];
  }
}

// A long line of the kind generated clients leave in hand-edited code:
export const ORDER_COLUMNS = ['id', 'status', 'currency', 'items', 'shipping_address', 'placed_at', 'paid_at', 'shipped_at', 'delivered_at', 'cancelled_at', 'cancel_reason', 'customer_id', 'coupon_code', 'gift_message', 'internal_note', 'created_by', 'updated_by', 'version'] as const satisfies readonly string[];
