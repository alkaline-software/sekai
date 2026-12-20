<?php

declare(strict_types=1);

/**
 * Order dashboard for Pemberton & Achebe Ceramics (a fictional studio).
 *
 * Loads orders from SQLite, groups them by status, fetches shipping quotes
 * concurrently with fibers, and renders an HTML page.
 *
 * @package   PembertonAchebe\Dashboard
 * @author    Ifeoma Pemberton <ifeoma@example.test>
 * @license   MIT
 * @since     2.3.0
 */

namespace PembertonAchebe\Dashboard;

use Attribute;
use DateTimeImmutable;
use Fiber;
use InvalidArgumentException;
use Override;
use PDO;
use Stringable;

#[Attribute(Attribute::TARGET_PROPERTY | Attribute::TARGET_PARAMETER)]
final class Column
{
    public function __construct(public string $name, public bool $sortable = false) {}
}

enum Status: string
{
    case Pending   = 'pending';
    case Paid      = 'paid';
    case Shipped   = 'shipped';
    case Refunded  = 'refunded';
    case Cancelled = 'cancelled';

    const string DEFAULT_LABEL = 'Unknown';

    public function label(string $locale = 'en'): string
    {
        return match ([$this, $locale]) {
            [self::Pending, 'en'] => 'Waiting for payment',
            [self::Pending, 'ja'] => '支払い待ち',
            [self::Paid, 'en'], [self::Paid, 'fr'] => $locale === 'fr' ? 'Payée' : 'Paid',
            [self::Shipped, 'zh'] => '已发货',
            [self::Shipped, 'ko'] => '배송됨',
            [self::Refunded, 'ar'] => 'تم الاسترداد',
            default => ucfirst($this->value),
        };
    }

    public function color(): string
    {
        return match (true) {
            $this === self::Paid, $this === self::Shipped => '#2f7d4a',
            $this === self::Pending => '#b8860b',
            default => '#9b2c2c',
        };
    }
}

interface Money extends Stringable
{
    public function cents(): int;
}

final readonly class Price implements Money
{
    public function __construct(
        private int $cents,
        private string $currency = 'USD',
    ) {
        if ($cents < 0) {
            throw new InvalidArgumentException("Negative price: {$cents} {$currency}");
        }
    }

    public function cents(): int { return $this->cents; }

    #[Override]
    public function __toString(): string
    {
        $symbol = ['USD' => '$', 'EUR' => '€', 'JPY' => '¥', 'KRW' => '₩'][$this->currency] ?? $this->currency . ' ';
        return $symbol . number_format($this->cents / 100, decimals: 2, thousands_separator: ',');
    }
}

final readonly class Order
{
    public function __construct(
        #[Column('id', sortable: true)] public int $id,
        #[Column('customer')] public string $customer,
        #[Column('status', sortable: true)] public Status $status,
        #[Column('total', sortable: true)] public Price $total,
        public DateTimeImmutable $placedAt,
        public array $meta = [],
    ) {}

    public static function fromRow(array $row): self
    {
        return new self(
            id: (int) $row['id'],
            customer: trim($row['customer']),
            status: Status::tryFrom($row['status']) ?? Status::Pending,
            total: new Price((int) $row['total_cents'], currency: $row['currency'] ?? 'USD'),
            placedAt: new DateTimeImmutable($row['placed_at']),
            meta: json_decode($row['meta'] ?? '{}', associative: true, flags: JSON_THROW_ON_ERROR),
        );
    }
}

final class Repository
{
    private const string SQL = <<<SQL
        SELECT o.id, c.name AS customer, o.status, o.total_cents, o.currency,
               o.placed_at, o.meta
        FROM orders o
        JOIN customers c ON c.id = o.customer_id
        WHERE o.placed_at >= :since
          AND o.status IN ('pending', 'paid', 'shipped')
        ORDER BY o.placed_at DESC
        LIMIT 200
        SQL;

    public function __construct(private PDO $db) {}

    /** @return list<Order> */
    public function since(DateTimeImmutable $since): array
    {
        $stmt = $this->db->prepare(self::SQL);
        $stmt->execute(['since' => $since->format('Y-m-d')]);
        return array_map(Order::fromRow(...), $stmt->fetchAll(PDO::FETCH_ASSOC));
    }
}

/**
 * Fetch shipping quotes for many orders at once, each in its own fiber.
 *
 * @param list<Order> $orders
 * @return array<int, string> order id => quote text
 */
function quotes(array $orders): array
{
    $fibers = [];
    foreach ($orders as $order) {
        $fiber = new Fiber(function (Order $o): string {
            $zone = Fiber::suspend("asked {$o->id}");
            return sprintf('%s via zone %s', $o->meta['carrier'] ?? 'post', $zone);
        });
        $fiber->start($order);
        $fibers[$order->id] = $fiber;
    }
    $out = [];
    foreach ($fibers as $id => $fiber) {
        $fiber->resume(preg_match('/^(?:JP|KR|CN)-\d+$/', $orders[0]->meta['postcode'] ?? '') ? 'Asia' : 'Atlantic');
        $out[$id] = $fiber->getReturn();
    }
    return $out;
}

function slug(string $name): string
{
    $s = preg_replace('~[^\pL\d]+~u', '-', $name);
    $s = preg_replace_callback('/(?<=-)([a-z])/', fn(array $m): string => strtoupper($m[1]), $s ?? '');
    return strtolower(trim((string) $s, '-'));
}

$db = new PDO('sqlite:' . ($_ENV['ORDERS_DB'] ?? __DIR__ . '/orders.sqlite'), options: [PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION]);
$orders = (new Repository($db))->since(new DateTimeImmutable('-30 days'));
$byStatus = [];
foreach ($orders as $o) {
    $byStatus[$o->status->value][] = $o;
}
$quotes = $orders ? quotes($orders) : [];
$config = ['title' => 'Orders · 注文 · 주문', 'locale' => $_GET['lang'] ?? 'en', 'theme' => ['accent' => '#c05621']];
$nowdoc = <<<'TXT'
    Nothing in a nowdoc is expanded: $config['title'] and {$x} stay as written.
    TXT;
$banner = "Showing {$config['title']} for {$_SERVER['REMOTE_ADDR']} in \"{$config['locale']}\" with accent {$config['theme']['accent']}\t✓";
$longHelp = 'Orders appear here once they are paid or awaiting payment; refunded and cancelled orders are hidden by default and can be shown from the filter menu, and every total is shown in the currency the customer paid in, converted for the summary row at the rate published by the bank on the morning the order was placed.';
?>
<!DOCTYPE html>
<html lang="<?= htmlspecialchars($config['locale']) ?>">
<head>
  <meta charset="utf-8">
  <title><?= htmlspecialchars($config['title']) ?></title>
  <style>
    :root { --accent: <?= $config['theme']['accent'] ?>; }
    .status { border-radius: 999px; padding: 2px 10px; color: white; }
    td.money { text-align: right; font-variant-numeric: tabular-nums; }
  </style>
</head>
<body>
  <h1><?= htmlspecialchars($config['title']) ?></h1>
  <p title="<?= htmlspecialchars($longHelp, ENT_QUOTES) ?>"><?= $banner ?></p>
  <?php foreach (Status::cases() as $status): ?>
    <?php $rows = $byStatus[$status->value] ?? []; if (!$rows) continue; ?>
    <section id="<?= slug($status->name) ?>">
      <h2><span class="status" style="background: <?= $status->color() ?>"><?= $status->label($config['locale']) ?></span> (<?= count($rows) ?>)</h2>
      <table>
        <thead><tr><th>#</th><th>Customer</th><th>Placed</th><th>Total</th><th>Shipping</th></tr></thead>
        <tbody>
        <?php foreach ($rows as $row): ?>
          <tr data-id="<?= $row->id ?>">
            <td><?= $row->id ?></td>
            <td dir="auto"><?= htmlspecialchars($row->customer) ?></td>
            <td><?= $row->placedAt->format('j M Y, H:i') ?></td>
            <td class="money"><?= $row->total ?></td>
            <td><?= $quotes[$row->id] ?? '—' ?></td>
          </tr>
        <?php endforeach; ?>
        </tbody>
      </table>
    </section>
  <?php endforeach; ?>
  <footer><pre><?= htmlspecialchars($nowdoc) ?></pre><p dir="rtl">شكراً لتسوقكم · תודה על הקנייה 🏺</p></footer>
  <script>
    document.querySelectorAll('tr[data-id]').forEach(tr => tr.addEventListener('click', () => {
      location.hash = `order-${tr.dataset.id}`;
    }));
  </script>
</body>
</html>
