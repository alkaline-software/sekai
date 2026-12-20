/*
 * inventory-service.scala
 *
 * Stock levels for a fictional chain of tea shops, Steep & Leaf.
 * Scala 3: enums with parameters, given and using, extension methods,
 * opaque types, union and intersection types, match types, and both the
 * indentation syntax and braces in one file.
 *
 * /* Scala block comments nest too. */
 */
package leaf.inventory

import scala.concurrent.{ExecutionContext, Future}
import scala.concurrent.duration.*
import scala.util.{Failure, Success, Try}
import scala.annotation.{tailrec, targetName}

// ---- opaque types ----------------------------------------------------------

object ids:
  opaque type Sku = String
  object Sku:
    private val Pattern = raw"[A-Z]{2,4}-\d{3,5}".r
    def apply(raw: String): Either[String, Sku] =
      if Pattern.matches(raw) then Right(raw) else Left(s"not a SKU: \"$raw\"")
    def unsafe(raw: String): Sku = raw
  extension (s: Sku) def value: String = s

  opaque type Grams = Int
  object Grams:
    def apply(n: Int): Grams = math.max(0, n)
  extension (g: Grams)
    @targetName("plusGrams") def +(o: Grams): Grams = g + o
    @targetName("minusGrams") def -(o: Grams): Grams = math.max(0, g - o)
    def kg: Double = g / 1000.0
    def toInt: Int = g

import ids.*

// ---- enums -----------------------------------------------------------------

enum Origin(val country: String, val label: String):
  case Uji      extends Origin("JP", "宇治")
  case Hangzhou extends Origin("CN", "杭州")
  case Boseong  extends Origin("KR", "보성")
  case Darjeeling extends Origin("IN", "Darjeeling")
  case Blend(parts: List[Origin]) extends Origin("--", "blend")

enum StockEvent:
  case Received(sku: Sku, amount: Grams, from: Origin)
  case Sold(sku: Sku, amount: Grams, store: String)
  case Spoiled(sku: Sku, amount: Grams, reason: String)
  case Counted(sku: Sku, actual: Grams)

// ---- type classes with given and using ------------------------------------

trait Show[A]:
  extension (a: A) def show: String

given Show[Grams] with
  extension (g: Grams) def show: String = if g.toInt >= 1000 then f"${g.kg}%.2f kg" else s"${g.toInt} g"

given Show[Origin] with
  extension (o: Origin) def show: String = o match
    case Origin.Blend(parts) => parts.map(_.label).mkString("blend of ", " + ", "")
    case other               => s"${other.label} (${other.country})"

given [A: Show]: Show[List[A]] with
  extension (as: List[A]) def show: String = as.map(_.show).mkString("[", ", ", "]")

def describe[A](a: A)(using s: Show[A]): String = a.show

// ---- match types and union types -------------------------------------------

type Elem[X] = X match
  case String      => Char
  case Array[t]    => t
  case Iterable[t] => t

/** The first element; the result type depends on the argument's type. */
def firstOf[X](x: X): Elem[X] = x match
  case x: String      => x.charAt(0)
  case x: Array[t]    => x(0)
  case x: Iterable[t] => x.head

type Problem = IllegalArgumentException | NoSuchElementException
type Named = { def name: String }

// ---- the service, written with braces on purpose --------------------------

final class InventoryService(lowWater: Grams)(using ec: ExecutionContext) {
  private var levels = Map.empty[Sku, Grams]
  private var log = Vector.empty[StockEvent]

  def apply(event: StockEvent): Either[Problem, Grams] = synchronized {
    log :+= event
    event match {
      case StockEvent.Received(sku, amount, _) =>
        val next = levels.getOrElse(sku, Grams(0)) + amount
        levels = levels.updated(sku, next)
        Right(next)
      case StockEvent.Sold(sku, amount, _) if !levels.contains(sku) =>
        Left(NoSuchElementException(s"never stocked ${sku.value}"))
      case StockEvent.Sold(sku, amount, store) if levels(sku).toInt < amount.toInt =>
        Left(IllegalArgumentException(s"$store sold ${amount.show} of ${sku.value} but only ${levels(sku).show} is on hand"))
      case StockEvent.Sold(sku, amount, _) =>
        val next = levels(sku) - amount
        levels = levels.updated(sku, next)
        Right(next)
      case StockEvent.Spoiled(sku, amount, reason) =>
        val next = levels.getOrElse(sku, Grams(0)) - amount
        levels = levels.updated(sku, next)
        if reason.nonEmpty then Right(next) else Left(IllegalArgumentException("spoilage needs a reason"))
      case StockEvent.Counted(sku, actual) =>
        levels = levels.updated(sku, actual)
        Right(actual)
    }
  }

  def lowStock: List[(Sku, Grams)] =
    levels.toList.filter((_, g) => g.toInt < lowWater.toInt).sortBy(_._2.toInt)

  def reorderAsync(supplier: Sku => Future[Grams]): Future[Map[Sku, Grams]] =
    Future.traverse(lowStock) { case (sku, _) =>
      supplier(sku).map(sku -> _).recover { case _: java.util.concurrent.TimeoutException => sku -> Grams(0) }
    }.map(_.toMap)

  @tailrec
  private def replay(events: List[StockEvent], acc: Int = 0): Int = events match {
    case Nil => acc
    case head :: tail => replay(tail, acc + apply(head).fold(_ => 0, _ => 1))
  }

  def replayAll(events: StockEvent*): Int = replay(events.toList)
}

// ---- SQL, interpolators and strings ---------------------------------------

extension (sc: StringContext)
  def sql(args: Any*): (String, Seq[Any]) = (sc.parts.mkString("?"), args)

val restockQuery = """
  |SELECT sku, SUM(grams) AS grams
  |FROM stock_events
  |WHERE kind IN ('received', 'counted')
  |  AND happened_at > now() - INTERVAL '30 days'   -- "the last month"
  |GROUP BY sku
  |HAVING SUM(grams) < :low_water
  |""".stripMargin

val (byStore, params) = sql"SELECT * FROM sales WHERE store = ${"Kyoto Station"} AND sku = ${"GRN-0042"}"
val greeting = s"Welcome to Steep & Leaf · 欢迎 · ようこそ · 환영합니다 · أهلا وسهلا \u2615 ${1 + 1} cups"
val formatted = f"${3.14159}%.2f grams, ${42}%05d units, ${"tea"}%-8s|"
val rawPath = raw"C:\inventory\exports\2026\stock.csv has \n as two characters"
val escapes = "tab\t quote\" backslash\\ unicode\u00E9 octal-free"
val tastingNote = "First flush, picked in late April on the terraces above the river: a pale gold liquor, notes of fresh-cut grass, chestnut and a little sea air; steep 70 °C for 60 seconds, then 75 °C for 30 seconds on the second infusion; 新茶、春摘み; 햇차, 봄에 땀; keep sealed, away from light."
val `type` = "backticked identifier"; val 茶葉 = Origin.Uji

@main def demo(): Unit =
  given ExecutionContext = ExecutionContext.global
  val service = InventoryService(Grams(500))
  val matcha = Sku.unsafe("MAT-001")
  val sencha = Sku("SEN-0420").getOrElse(Sku.unsafe("SEN-0000"))
  val results = List(
    StockEvent.Received(matcha, Grams(2000), Origin.Uji),
    StockEvent.Received(sencha, Grams(800), Origin.Blend(List(Origin.Uji, Origin.Hangzhou))),
    StockEvent.Sold(matcha, Grams(1700), "Kyoto Station"),
    StockEvent.Sold(sencha, Grams(900), "Seoul Seongsu"),
  ).map(service.apply)
  results.foreach {
    case Right(level)                       => println(s"ok, now ${level.show}")
    case Left(e: IllegalArgumentException)  => println(s"refused: ${e.getMessage}")
    case Left(e)                            => println(s"error: $e")
  }
  println(describe(service.lowStock.map(_._2)))
  println(firstOf("抹茶"))
  println(describe(Origin.Blend(List(Origin.Boseong, Origin.Darjeeling))))
