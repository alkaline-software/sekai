/*
 * order-pipeline.java
 *
 * An order-processing pipeline for a fictional bakery chain, Crumb & Co.
 * Java 21: records, sealed hierarchies, record patterns in switch, text
 * blocks, virtual threads and generic bounds with wildcards.
 *
 * The file name is not a class name, so every class here is package-private.
 */
package co.crumb.orders;

import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
import java.math.BigDecimal;
import java.math.RoundingMode;
import java.time.Duration;
import java.time.Instant;
import java.util.*;
import java.util.concurrent.*;
import java.util.function.Function;
import java.util.function.Predicate;
import java.util.stream.Collectors;

@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.TYPE, ElementType.METHOD})
@interface Audited {
    String value() default "orders";
    int retentionDays() default 90;
}

/** Money in a currency, never a double. */
record Money(BigDecimal amount, Currency currency) implements Comparable<Money> {
    Money {
        Objects.requireNonNull(currency, "currency");
        amount = amount.setScale(currency.getDefaultFractionDigits(), RoundingMode.HALF_EVEN);
    }

    static Money of(String amount, String code) {
        return new Money(new BigDecimal(amount), Currency.getInstance(code));
    }

    Money plus(Money other) {
        if (!currency.equals(other.currency)) {
            throw new IllegalArgumentException("cannot add %s to %s".formatted(other.currency, currency));
        }
        return new Money(amount.add(other.amount), currency);
    }

    Money times(int n) { return new Money(amount.multiply(BigDecimal.valueOf(n)), currency); }

    @Override
    public int compareTo(Money o) { return amount.compareTo(o.amount); }

    @Override
    public String toString() { return currency.getSymbol(Locale.US) + amount.toPlainString(); }
}

record LineItem(String sku, String name, int quantity, Money unitPrice) {}

sealed interface Payment permits Payment.Card, Payment.GiftCard, Payment.Cash {
    record Card(String last4, String network) implements Payment {}
    record GiftCard(String code, Money balance) implements Payment {}
    record Cash(Money tendered) implements Payment {}
}

sealed interface Event permits Placed, Paid, Shipped, Cancelled {}
record Placed(String orderId, List<LineItem> items, Instant at) implements Event {}
record Paid(String orderId, Payment payment, Money total) implements Event {}
record Shipped(String orderId, String carrier, Optional<String> tracking) implements Event {}
record Cancelled(String orderId, String reason) implements Event {}

final class Repository<K extends Comparable<? super K>, V> {
    private final NavigableMap<K, V> rows = new ConcurrentSkipListMap<>();

    void put(K key, V value) { rows.put(key, value); }

    Optional<V> get(K key) { return Optional.ofNullable(rows.get(key)); }

    <R> List<R> query(Predicate<? super V> where, Function<? super V, ? extends R> select) {
        return rows.values().stream().filter(where).<R>map(select).collect(Collectors.toUnmodifiableList());
    }

    static <T extends Comparable<? super T>> T max(Collection<? extends T> xs) {
        return Collections.max(xs);
    }
}

@Audited(value = "pipeline", retentionDays = 365)
final class Pipeline {
    static final String SCHEMA = """
        CREATE TABLE IF NOT EXISTS orders (
            id          TEXT PRIMARY KEY,
            status      TEXT NOT NULL CHECK (status IN ('placed', 'paid', 'shipped', 'cancelled')),
            total_cents BIGINT,
            note        TEXT DEFAULT '',     -- "fragile", "壊れ物", "깨지기 쉬움"
            updated_at  TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
        );
        """;

    static final String RECEIPT = """
        Crumb & Co. \u00B7 Receipt
        Order:  %s
        Items:  %d
        Total:  %s
        Thank you! 谢谢！ありがとう！감사합니다! شكرا \uD83E\uDD50
        A line joined \
        to the next one, and a kept trailing space:\s
        """;

    private final Repository<String, String> statuses = new Repository<>();
    private final Map<String, Money> totals = new ConcurrentHashMap<>();

    String describe(Event e) {
        return switch (e) {
            case Placed(var id, var items, var at) when items.isEmpty() -> "order %s placed empty at %s?".formatted(id, at);
            case Placed(var id, var items, var _at) -> "order %s placed with %d line(s)".formatted(id, items.size());
            case Paid(var id, Payment.Card(var last4, var network), var total) -> "%s paid %s by %s ending %s".formatted(id, total, network, last4);
            case Paid(var id, Payment.GiftCard(var code, Money(var bal, var cur)), var total) when bal.compareTo(total.amount()) < 0 ->
                "%s: gift card %s short by %s %s".formatted(id, code.substring(0, 4) + "\u2026", total.amount().subtract(bal), cur);
            case Paid(var id, Payment p, var total) -> "%s paid %s (%s)".formatted(id, total, p.getClass().getSimpleName());
            case Shipped(var id, var carrier, var tracking) -> id + " shipped via " + carrier + tracking.map(t -> " #" + t).orElse("");
            case Cancelled c -> {
                var reason = c.reason().isBlank() ? "(no reason)" : c.reason();
                yield "%s cancelled: %s".formatted(c.orderId(), reason);
            }
        };
    }

    void apply(Event e) {
        String status = switch (e) {
            case Placed p -> { totals.put(p.orderId(), total(p.items())); yield "placed"; }
            case Paid p -> "paid";
            case Shipped s -> "shipped";
            case Cancelled c -> "cancelled";
        };
        String id = switch (e) {
            case Placed p -> p.orderId();
            case Paid p -> p.orderId();
            case Shipped s -> s.orderId();
            case Cancelled c -> c.orderId();
        };
        statuses.put(id, status);
    }

    static Money total(List<LineItem> items) {
        return items.stream().map(i -> i.unitPrice().times(i.quantity())).reduce(Money::plus).orElse(Money.of("0", "USD"));
    }

    String receipt(String orderId, int itemCount) {
        return RECEIPT.formatted(orderId, itemCount, totals.getOrDefault(orderId, Money.of("0", "USD")));
    }

    List<String> paidOrders() { return statuses.query("paid"::equals, String::toUpperCase); }
}

class Main {
    // Unicode identifiers are legal in Java.
    static final String 店名 = "Crumb & Co. 銀座店";
    static final char ESC = '\u001B', TAB = '\t', QUOTE = '\'', NUL = '\0';

    public static void main(String[] args) throws Exception {
        var pipeline = new Pipeline();
        var croissant = new LineItem("CR-001", "Croissant au beurre", 3, Money.of("3.40", "USD"));
        var melonpan = new LineItem("MP-014", "メロンパン", 2, Money.of("2.75", "USD"));
        List<Event> events = List.of(
            new Placed("A-1001", List.of(croissant, melonpan), Instant.parse("2026-12-21T07:30:00Z")),
            new Paid("A-1001", new Payment.Card("4242", "Visa"), Money.of("15.70", "USD")),
            new Shipped("A-1001", "Bike courier", Optional.empty()),
            new Placed("A-1002", List.of(), Instant.parse("2026-12-21T07:31:10Z")),
            new Paid("A-1002", new Payment.GiftCard("GIFT-7781-XQ", Money.of("5.00", "USD")), Money.of("9.25", "USD")),
            new Cancelled("A-1003", "  ")
        );

        try (ExecutorService pool = Executors.newVirtualThreadPerTaskExecutor()) {
            List<Future<String>> lines = new ArrayList<>();
            for (Event e : events) lines.add(pool.submit(() -> { pipeline.apply(e); return pipeline.describe(e); }));
            for (Future<String> f : lines) System.out.println(f.get(2, TimeUnit.SECONDS));
        }

        System.out.print(pipeline.receipt("A-1001", 5));
        System.out.printf("%s%c[1mpaid:%c[0m %s%n", 店名 + TAB, ESC, ESC, pipeline.paidOrders());
        System.out.println("A long log line to check soft wrapping: event=order.paid order=A-1001 store=\"" + 店名 + "\" amount=15.70 currency=USD card=Visa last4=4242 terminal=GNZ-03 cashier=\"M. Okafor\" latency_ms=184 retries=0 region=ap-northeast-1 build=2026.12.3+sha.4f9c2e1 feature_flags=[\"new-receipts\",\"virtual-threads\"] timeout=" + Duration.ofSeconds(2));
    }
}
