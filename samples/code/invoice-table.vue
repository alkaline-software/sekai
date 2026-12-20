<!--
  InvoiceTable.vue: a Vue 3.5 single-file component.
  Exercises: <script setup lang="ts"> with generics, defineProps/defineEmits/
  defineModel/defineSlots, v-for with destructuring and index, v-if/v-else-if,
  v-show, v-model modifiers, dynamic and shorthand bindings, named and scoped
  slots, Teleport, Transition, an i18n block, and <style scoped> with v-bind().
-->
<script setup lang="ts" generic="Row extends { id: string; amount: number; currency: string }">
import { computed, ref, watch, useTemplateRef, onMounted } from 'vue';

export interface Column<R> {
  key: keyof R & string;
  label: string;
  align?: 'start' | 'end' | 'center';
  format?: (value: R[keyof R], row: R) => string;
}

const props = withDefaults(
  defineProps<{
    rows: Row[];
    columns: Column<Row>[];
    locale?: string;
    pageSize?: number;
    accent?: string;
  }>(),
  { locale: 'en-US', pageSize: 10, accent: '#3b6fd8' },
);

const emit = defineEmits<{
  select: [row: Row];
  'export-csv': [rows: Row[], filename: string];
}>();

const selected = defineModel<Set<string>>('selected', { default: () => new Set() });
const query = defineModel<string>('query', { default: '' });

defineSlots<{
  cell(props: { row: Row; column: Column<Row>; value: unknown }): any;
  empty(): any;
  toolbar(props: { count: number; total: string }): any;
}>();

const page = ref(0);
const sortKey = ref<keyof Row | null>(null);
const sortDir = ref<1 | -1>(1);
const tableEl = useTemplateRef<HTMLTableElement>('table');
const showConfirm = ref(false);

const filtered = computed(() => {
  const q = query.value.trim().toLocaleLowerCase(props.locale);
  if (!q) return props.rows;
  return props.rows.filter((row) => props.columns.some(({ key }) => String(row[key]).toLocaleLowerCase(props.locale).includes(q)));
});

const sorted = computed(() => {
  const key = sortKey.value;
  if (!key) return filtered.value;
  return [...filtered.value].sort((a, b) => {
    const [x, y] = [a[key], b[key]];
    return (typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y), props.locale, { numeric: true })) * sortDir.value;
  });
});

const pageRows = computed(() => sorted.value.slice(page.value * props.pageSize, (page.value + 1) * props.pageSize));
const pages = computed(() => Math.max(1, Math.ceil(sorted.value.length / props.pageSize)));

const total = computed(() => {
  const byCurrency = Object.groupBy(filtered.value, (r) => r.currency);
  return Object.entries(byCurrency)
    .map(([cur, rows]) => new Intl.NumberFormat(props.locale, { style: 'currency', currency: cur }).format(rows!.reduce((s, r) => s + r.amount, 0)))
    .join(' + ');
});

watch(query, () => (page.value = 0));
watch(pages, (n) => { if (page.value >= n) page.value = n - 1; });

function toggleSort(key: keyof Row) {
  sortDir.value = sortKey.value === key ? (sortDir.value === 1 ? -1 : 1) : 1;
  sortKey.value = key;
}

function toggleRow(id: string, checked: boolean) {
  const next = new Set(selected.value);
  checked ? next.add(id) : next.delete(id);
  selected.value = next;
}

function exportCsv() {
  const quote = (v: unknown) => `"${String(v).replace(/"/g, '""')}"`;
  const rows = sorted.value.filter((r) => selected.value.size === 0 || selected.value.has(r.id));
  emit('export-csv', rows, `invoices-${new Date().toISOString().slice(0, 10)}.csv`);
  console.debug([props.columns.map((c) => quote(c.label)).join(','), ...rows.map((r) => props.columns.map((c) => quote(r[c.key])).join(','))].join('\r\n'));
  showConfirm.value = false;
}

onMounted(() => tableEl.value?.querySelector<HTMLElement>('th button')?.focus({ preventScroll: true }));
</script>

<template>
  <div class="invoice-table" :dir="['ar', 'he'].includes(locale.split('-')[0]!) ? 'rtl' : 'ltr'">
    <div class="toolbar">
      <input v-model.trim="query" type="search" :placeholder="$t('search')" :aria-label="$t('search')" />
      <slot name="toolbar" :count="filtered.length" :total="total">
        <span class="summary">{{ filtered.length }} · {{ total || '—' }}</span>
      </slot>
      <button type="button" :disabled="!filtered.length" @click="showConfirm = true">⬇ CSV</button>
    </div>

    <table ref="table">
      <thead>
        <tr>
          <th scope="col" class="check"><span class="visually-hidden">Select</span></th>
          <th v-for="col in columns" :key="col.key" scope="col" :class="`align-${col.align ?? 'start'}`" :aria-sort="sortKey === col.key ? (sortDir === 1 ? 'ascending' : 'descending') : 'none'">
            <button type="button" @click="toggleSort(col.key)">
              {{ col.label }}
              <span v-if="sortKey === col.key" aria-hidden="true">{{ sortDir === 1 ? '▲' : '▼' }}</span>
            </button>
          </th>
        </tr>
      </thead>
      <TransitionGroup tag="tbody" name="row">
        <tr v-for="(row, i) in pageRows" :key="row.id" :class="{ odd: i % 2, picked: selected.has(row.id) }" @dblclick="emit('select', row)">
          <td class="check">
            <input type="checkbox" :checked="selected.has(row.id)" @change="toggleRow(row.id, ($event.target as HTMLInputElement).checked)" />
          </td>
          <td v-for="{ key, align, format } in columns" :key="key" :class="`align-${align ?? 'start'}`">
            <slot name="cell" :row="row" :column="columns.find((c) => c.key === key)!" :value="row[key]">
              {{ format ? format(row[key], row) : row[key] }}
            </slot>
          </td>
        </tr>
        <tr v-if="!pageRows.length" key="empty">
          <td :colspan="columns.length + 1" class="empty"><slot name="empty">No invoices match “{{ query }}”.</slot></td>
        </tr>
      </TransitionGroup>
    </table>

    <nav v-show="pages > 1" class="pager" aria-label="Pages">
      <button type="button" :disabled="page === 0" @click="page--">‹</button>
      <template v-for="n in pages" :key="n">
        <button v-if="n === 1 || n === pages || Math.abs(n - 1 - page) <= 1" type="button" :aria-current="n - 1 === page ? 'page' : undefined" @click="page = n - 1">{{ n }}</button>
        <span v-else-if="Math.abs(n - 1 - page) === 2" aria-hidden="true">…</span>
      </template>
      <button type="button" :disabled="page >= pages - 1" @click="page++">›</button>
    </nav>

    <Teleport to="body">
      <Transition name="fade">
        <div v-if="showConfirm" class="dialog" role="dialog" aria-modal="true" @keydown.esc="showConfirm = false">
          <p>{{ $t('confirm', { n: selected.size || filtered.length }) }}</p>
          <button type="button" @click="exportCsv">OK</button>
          <button type="button" @click.self="showConfirm = false">Cancel</button>
        </div>
      </Transition>
    </Teleport>
  </div>
</template>

<i18n lang="json">
{
  "en": { "search": "Search invoices", "confirm": "Export {n} invoices?" },
  "ja": { "search": "請求書を検索", "confirm": "{n} 件の請求書を書き出しますか？" },
  "ko": { "search": "청구서 검색", "confirm": "청구서 {n}건을 내보낼까요?" },
  "zh-Hans": { "search": "搜索发票", "confirm": "导出 {n} 张发票？" },
  "ar": { "search": "البحث في الفواتير", "confirm": "تصدير {n} فاتورة؟" }
}
</i18n>

<style scoped lang="scss">
$row-height: 2.5rem;

.invoice-table {
  --accent: v-bind('props.accent');
  font-variant-numeric: tabular-nums;
}

table { inline-size: 100%; border-collapse: collapse; }

th button {
  all: unset;
  cursor: pointer;
  &:focus-visible { outline: 2px solid var(--accent); }
}

tr {
  block-size: $row-height;
  &.odd { background: color-mix(in srgb, var(--accent) 4%, transparent); }
  &.picked { background: color-mix(in srgb, var(--accent) 14%, transparent); }
}

.align-end { text-align: end; }
.align-center { text-align: center; }

:deep(.amount-negative) { color: #c62828; }
:slotted(.badge) { border-radius: 999px; }

.row-move, .row-enter-active, .row-leave-active { transition: all 0.2s ease; }
.row-enter-from, .row-leave-to { opacity: 0; transform: translateY(-4px); }
.fade-enter-active, .fade-leave-active { transition: opacity 0.15s; }
.fade-enter-from, .fade-leave-to { opacity: 0; }
</style>
