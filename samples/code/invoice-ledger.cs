// invoice-ledger.cs: the ledger of a fictional design studio, Northwind
// Lanterns. C# 12: records, primary constructors, raw and interpolated
// strings, list and property patterns, async streams, LINQ and generics
// with constraints.

#nullable enable
#define LEDGER_AUDIT

using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using System.Runtime.CompilerServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Threading;
using System.Threading.Tasks;

namespace Northwind.Ledger;

/// <summary>An amount of money in one currency.</summary>
/// <remarks>Stored in minor units (cents) so sums never drift.</remarks>
public readonly record struct Money(long Minor, string Currency) : IComparable<Money>
{
    public static Money Of(decimal major, string currency = "USD") => new((long)Math.Round(major * 100m, MidpointRounding.ToEven), currency);

    public static Money operator +(Money a, Money b) =>
        a.Currency == b.Currency ? a with { Minor = a.Minor + b.Minor } : throw new InvalidOperationException($"{a.Currency} + {b.Currency}");

    public int CompareTo(Money other) => Minor.CompareTo(other.Minor);

    public override string ToString() => (Minor / 100m).ToString("C", Currency switch
    {
        "JPY" => CultureInfo.GetCultureInfo("ja-JP"),
        "EUR" => CultureInfo.GetCultureInfo("fr-FR"),
        "KRW" => CultureInfo.GetCultureInfo("ko-KR"),
        _ => CultureInfo.GetCultureInfo("en-US"),
    });
}

public enum Status { Draft, Sent, Paid, Overdue, Void }

[JsonPolymorphic(TypeDiscriminatorPropertyName = "kind")]
[JsonDerivedType(typeof(Hourly), "hourly")]
[JsonDerivedType(typeof(Fixed), "fixed")]
public abstract record Line(string Description);
public sealed record Hourly(string Description, decimal Hours, Money Rate) : Line(Description);
public sealed record Fixed(string Description, Money Amount) : Line(Description);

public sealed record Invoice(string Number, string Client, DateOnly Issued, DateOnly Due, Status Status, IReadOnlyList<Line> Lines)
{
    [JsonIgnore]
    public Money Total => Lines.Aggregate(Money.Of(0), (sum, line) => sum + line switch
    {
        Hourly { Hours: > 0 } h => h.Rate with { Minor = (long)(h.Rate.Minor * h.Hours) },
        Hourly => Money.Of(0),
        Fixed f => f.Amount,
        _ => throw new NotSupportedException(line.GetType().Name),
    });
}

/// <summary>A repository that works for any keyed record.</summary>
public interface IKeyed<out TKey> where TKey : notnull { TKey Key { get; } }

public class Store<TKey, TValue>(IEqualityComparer<TKey>? comparer = null)
    where TKey : notnull, IComparable<TKey>
    where TValue : class
{
    private readonly Dictionary<TKey, TValue> _rows = new(comparer ?? EqualityComparer<TKey>.Default);

    public TValue this[TKey key]
    {
        get => _rows.TryGetValue(key, out var v) ? v : throw new KeyNotFoundException($"no row \"{key}\"");
        set => _rows[key] = value;
    }

    public IEnumerable<TValue> Where(Func<TValue, bool> predicate) => _rows.Values.Where(predicate);

    public async IAsyncEnumerable<TValue> StreamAsync([EnumeratorCancellation] CancellationToken ct = default)
    {
        foreach (var key in _rows.Keys.Order())
        {
            ct.ThrowIfCancellationRequested();
            await Task.Yield();
            yield return _rows[key];
        }
    }
}

public static class Ledger
{
    public const string Schema = """
        CREATE TABLE invoices (
            number     TEXT PRIMARY KEY,           -- "NL-2026-0142"
            client     TEXT NOT NULL,
            issued     DATE NOT NULL,
            due        DATE NOT NULL CHECK (due >= issued),
            status     TEXT NOT NULL DEFAULT 'draft',
            total_minor BIGINT
        );
        """;

    public const string Footer = "Payment is due within 30 days of the invoice date. Please include the invoice number with your transfer. Late payments accrue interest at 1.5% per month. お支払いは請求日から30日以内にお願いいたします。납부 기한은 청구일로부터 30일입니다。 Merci de votre confiance. Vielen Dank für Ihren Auftrag. ¡Gracias por su confianza!";

    public static string OverdueQuery(DateOnly today, string? client) => $$"""
        SELECT number, client, due, total_minor
        FROM invoices
        WHERE status IN ('sent', 'overdue')
          AND due < '{{today:yyyy-MM-dd}}'
          {{(client is null ? "" : $"AND client = '{client.Replace("'", "''")}'")}}
        ORDER BY due; -- braces stay literal here: { "json": true }
        """;

    public static string Describe(Invoice inv) => inv switch
    {
        { Status: Status.Void } => $"{inv.Number}: void",
        { Status: Status.Paid, Total.Minor: 0 } => $"{inv.Number}: paid, nothing owed",
        { Lines: [] } => $"{inv.Number}: no lines yet",
        { Lines: [Fixed only] } => $"{inv.Number}: one fixed fee, {only.Amount}",
        { Lines: [Hourly first, .., var last] } when last is Fixed => $"{inv.Number}: starts with {first.Hours}h, ends with a fee",
        { Due: var d, Status: Status.Sent or Status.Overdue } when d < DateOnly.FromDateTime(DateTime.Today) => $"{inv.Number}: overdue since {d:MMMM d}",
        _ => $"{inv.Number}: {inv.Status.ToString().ToLowerInvariant()}, {inv.Total}",
    };

    public static void Main()
    {
        var store = new Store<string, Invoice>(StringComparer.OrdinalIgnoreCase);
        store["NL-2026-0141"] = new("NL-2026-0141", "Kestrel Books", new(2026, 11, 2), new(2026, 12, 2), Status.Sent,
            [new Hourly("Cover design", 12.5m, Money.Of(95)), new Fixed("Print proofs", Money.Of(140))]);
        store["NL-2026-0142"] = new("NL-2026-0142", "株式会社ミズキ", new(2026, 12, 1), new(2026, 12, 31), Status.Draft,
            [new Fixed("ロゴ制作 / Logo", Money.Of(1200))]);
        store["NL-2026-0143"] = new("NL-2026-0143", "서울 커피", new(2026, 12, 5), new(2027, 1, 4), Status.Void, []);

        var byClient =
            from inv in store.Where(_ => true)
            where inv.Status != Status.Void
            group inv by inv.Client into g
            orderby g.Key
            select new { Client = g.Key, Count = g.Count(), Total = g.Select(i => i.Total).Aggregate((a, b) => a + b) };

        foreach (var row in byClient) Console.WriteLine($"{row.Client,-16}|{row.Count,3}|{row.Total,12}");
        foreach (var inv in store.Where(_ => true)) Console.WriteLine(Describe(inv));

        var path = @"C:\Ledger\exports\2026\""quoted"" folder\";
        var verbatimInterp = $@"Saved to {path} at {DateTime.UtcNow:O}; tabs stay \t literal here";
        var escapes = "tab\t nul\0 quote\" apostrophe\' backslash\\ bell\a unicode\u00E9 surrogate\U0001F4B8 hex\x41";
        var utf8 = "שלום · مرحبا · 你好 · こんにちは · 안녕하세요"u8;
        char[] marks = ['\'', '\\', '\u2713'];

#if LEDGER_AUDIT && !RELEASE
        Console.WriteLine(OverdueQuery(new DateOnly(2026, 12, 21), "Kestrel Books"));
        Console.WriteLine($"{verbatimInterp.Length} {escapes.Length} {utf8.Length} {new string(marks)}");
#elif DEBUG
        Console.WriteLine("debug build");
#else
        Console.WriteLine("release");
#endif

        var json = JsonSerializer.Serialize(store["NL-2026-0141"], new JsonSerializerOptions { WriteIndented = false, Encoder = System.Text.Encodings.Web.JavaScriptEncoder.UnsafeRelaxedJsonEscaping });
        Console.WriteLine(json);
        var sb = new StringBuilder().Append("A long audit line for soft wrapping: ").Append(string.Join("; ", Enumerable.Range(1, 12).Select(i => $"entry {i:D3} posted to account 4{i:D3}-revenue by \"Accounts Receivable\" with memo 'December retainer'")));
        Console.WriteLine(sb.ToString());
    }
}
