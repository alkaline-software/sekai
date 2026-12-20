# Run with: elixir -r rate-limiter.ex rate-limiter-test.exs
ExUnit.start(capture_log: true, exclude: [:slow])

defmodule Larkspur.RateLimiterTest do
  use ExUnit.Case, async: true

  alias Larkspur.RateLimiter, as: RL
  import ExUnit.CaptureLog

  @moduletag :limiter

  doctest Larkspur.RateLimiter

  setup context do
    capacity = Map.get(context, :capacity, 3)
    rate = Map.get(context, :rate, 1.0)
    pid = start_supervised!({RL, name: nil, capacity: capacity, rate: rate})
    %{pid: pid, capacity: capacity}
  end

  describe "check/3" do
    test "takes tokens until the bucket is empty", %{pid: pid} do
      assert {:ok, 2} = RL.check(pid, "tenant:aurora")
      assert {:ok, 1} = RL.check(pid, "tenant:aurora")
      assert {:ok, 0} = RL.check(pid, "tenant:aurora")
      assert {:error, {:wait, ms}} = RL.check(pid, "tenant:aurora")
      assert ms in 1..1_000
    end

    @tag capacity: 10
    test "a larger cost takes more tokens", %{pid: pid} do
      assert {:ok, 6} = RL.check(pid, "user:okafor", 4)
      assert {:error, {:wait, wait}} = RL.check(pid, "user:okafor", 9)
      assert_in_delta wait, 3_000, 50
    end

    test "keys are separate and normalized", %{pid: pid} do
      for key <- ["user:Ålesund", "user:ålesund", "  user:ÅLESUND  "] do
        assert {:ok, _} = RL.check(pid, key)
      end

      assert %{keys: 1, refused: 0} = RL.stats(pid)
    end

    test "keys in many scripts are accepted", %{pid: pid} do
      keys = ~w(user:王小明 user:김민지 user:さくら user:ليلى user:דניאל user:zoë ip:10.0.0.7)

      results = Enum.map(keys, &RL.check(pid, &1))
      assert Enum.all?(results, &match?({:ok, _}, &1)), "refused: #{inspect(Enum.zip(keys, results))}"
    end

    test "malformed keys are rejected and logged", %{pid: pid} do
      log =
        capture_log(fn ->
          assert {:error, :bad_key} = RL.check(pid, "session:🙃")
          assert {:error, :bad_key} = RL.check(pid, "user:" <> String.duplicate("x", 65))
        end)

      assert log =~ ~s(rejected malformed key "session:🙃")
      assert log =~ ~r/rejected malformed key "user:x{65}"/
    end

    test "a non-string key raises", %{pid: pid} do
      assert_raise ArgumentError, ~r/expected a string key, got: :atom/, fn ->
        RL.check(pid, :atom)
      end
    end
  end

  describe "refill" do
    @describetag rate: 50.0

    test "tokens come back over time", %{pid: pid, capacity: cap} do
      for _ <- 1..cap, do: {:ok, _} = RL.check(pid, "ip:192.0.2.1")
      assert {:error, {:wait, _}} = RL.check(pid, "ip:192.0.2.1")
      Process.sleep(60)
      assert {:ok, _} = RL.check(pid, "ip:192.0.2.1")
    end

    @tag :slow
    @tag timeout: :timer.seconds(30)
    test "a sweep drops idle buckets", %{pid: pid} do
      RL.check(pid, "tenant:idle")
      send(pid, :sweep)
      assert eventually(fn -> RL.stats(pid).keys == 0 end, 5_000)
    end
  end

  describe "init/1" do
    test "bad options stop the server" do
      Process.flag(:trap_exit, true)

      for {cap, rate} <- [{0, 1.0}, {5, -1}, {"ten", 1.0}, {1.5, 2.0}] do
        assert {:error, {:bad_options, {^cap, ^rate}}} = RL.start_link(name: nil, capacity: cap, rate: rate)
      end
    end
  end

  describe "concurrency" do
    @tag capacity: 100
    test "many callers never take more than the capacity", %{pid: pid} do
      results =
        1..250
        |> Task.async_stream(fn i -> RL.check(pid, "tenant:crowd", 1 + rem(i, 2)) end, max_concurrency: 32, ordered: false)
        |> Enum.map(fn {:ok, r} -> r end)

      taken =
        results
        |> Enum.zip(Stream.cycle([2, 1]))
        |> Enum.reduce(0, fn
          {{:ok, _}, cost}, acc -> acc + cost
          {{:error, {:wait, _}}, _}, acc -> acc
        end)

      assert taken <= 100
      assert %{refused: refused} = RL.stats(pid)
      assert refused == Enum.count(results, &match?({:error, _}, &1))
    end
  end

  test "the SQL template keeps its placeholders" do
    assert RL.sql() =~ "VALUES ($1, now(), $2)"
    assert RL.sql() =~ ~S|#{not interpolated in ~S}|
  end

  test "the help text is one long sentence" do
    assert String.length(RL.help()) > 300
    refute RL.help() =~ ~r/\n/
  end

  # Polls `fun` until it returns true or `timeout` ms pass.
  defp eventually(fun, timeout, step \\ 50)
  defp eventually(_fun, timeout, _step) when timeout <= 0, do: false

  defp eventually(fun, timeout, step) do
    if fun.() do
      true
    else
      Process.sleep(step)
      eventually(fun, timeout - step, step)
    end
  end
end

# A quick table of results after the suite, printed with a heredoc and sigils.
summary = """
Larkspur limiter suite
  scripts tested: #{Enum.join(~w(Latin 漢字 한글 かな العربية עברית), ", ")}
  sigils: #{inspect(~c"charlist")} #{inspect(~w[a b c]a)} #{inspect(~r/\d+/i)}
"""

IO.puts(summary)
