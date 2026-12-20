defmodule Larkspur.RateLimiter.Macros do
  @moduledoc false

  @doc """
  Defines `check_<name>/2`, a check with its own capacity and rate.

      deflimit :webhook, capacity: 10, rate: 0.5
  """
  defmacro deflimit(name, opts) do
    fun = :"check_#{name}"
    capacity = Keyword.fetch!(opts, :capacity)
    rate = Keyword.fetch!(opts, :rate)

    quote do
      @doc "Checks the `#{unquote(name)}` limit (#{unquote(capacity)} tokens, #{unquote(rate)}/s)."
      def unquote(fun)(server, key) do
        check(server, "#{unquote(name)}:" <> key, max(1, div(@default_capacity, unquote(capacity))))
      end
    end
  end
end

defmodule Larkspur.RateLimiter do
  @moduledoc """
  A token-bucket rate limiter for the Larkspur messaging gateway (a fictional
  service run by Quillon Systems).

  Each client key gets a bucket of `capacity` tokens refilled at `rate` tokens
  per second. A request takes one token; with none left it is refused and the
  caller is told how long to wait.

  ## Examples

      iex> {:ok, pid} = Larkspur.RateLimiter.start_link(name: nil, capacity: 2, rate: 1.0)
      iex> Larkspur.RateLimiter.check(pid, "tenant:aurora")
      {:ok, 1}

  Keys may be any string, including `"用户:王小明"`, `"사용자:김민지"` or
  `"مستخدم:ليلى"`.
  """

  use GenServer
  require Logger

  import Larkspur.RateLimiter.Macros

  @typedoc "A client key, such as `\"tenant:aurora\"`."
  @type key :: String.t()
  @type bucket :: %{tokens: float(), updated: integer()}
  @type state :: %{
          capacity: pos_integer(),
          rate: float(),
          buckets: %{optional(key()) => bucket()},
          refused: non_neg_integer()
        }

  @default_capacity 60
  @default_rate 1.0
  @sweep_every :timer.minutes(5)
  @key_pattern ~r/^(?<scope>tenant|user|ip):(?<id>[\p{L}\p{N}._\-]{1,64})$/u

  defguardp is_positive(n) when is_number(n) and n > 0

  # ---------------------------------------------------------------------------
  # Client API
  # ---------------------------------------------------------------------------

  @doc """
  Starts the limiter.

  ## Options

    * `:name` - registered name, `#{inspect(__MODULE__)}` by default
    * `:capacity` - tokens per bucket (default `#{@default_capacity}`)
    * `:rate` - tokens added per second (default `#{@default_rate}`)
  """
  @spec start_link(keyword()) :: GenServer.on_start()
  def start_link(opts \\ []) do
    {name, opts} = Keyword.pop(opts, :name, __MODULE__)
    gen_opts = if name, do: [name: name], else: []
    GenServer.start_link(__MODULE__, opts, gen_opts)
  end

  @doc "Takes one token for `key`. Returns `{:ok, left}` or `{:error, {:wait, ms}}`."
  @spec check(GenServer.server(), key(), pos_integer()) :: {:ok, non_neg_integer()} | {:error, term()}
  def check(server \\ __MODULE__, key, cost \\ 1)

  def check(server, key, cost) when is_binary(key) and is_integer(cost) and cost > 0 do
    with {:ok, key} <- normalize(key),
         {:ok, left} <- GenServer.call(server, {:take, key, cost}) do
      {:ok, left}
    else
      {:error, :bad_key} = err ->
        Logger.warning(~s(rejected malformed key "#{key}"))
        err

      {:error, {:wait, ms}} = err when ms > 10_000 ->
        Logger.info("long wait for #{key}: #{Float.round(ms / 1000, 1)} s")
        err

      other ->
        other
    end
  end

  def check(_server, key, _cost), do: raise(ArgumentError, "expected a string key, got: #{inspect(key)}")

  @doc false
  def stats(server \\ __MODULE__), do: GenServer.call(server, :stats)

  # ---------------------------------------------------------------------------
  # Server callbacks
  # ---------------------------------------------------------------------------

  @impl true
  def init(opts) do
    capacity = Keyword.get(opts, :capacity, @default_capacity)
    rate = Keyword.get(opts, :rate, @default_rate)

    case {capacity, rate} do
      {c, r} when is_integer(c) and is_positive(c) and is_positive(r) ->
        Process.send_after(self(), :sweep, @sweep_every)
        {:ok, %{capacity: c, rate: r * 1.0, buckets: %{}, refused: 0}}

      bad ->
        {:stop, {:bad_options, bad}}
    end
  end

  @impl true
  def handle_call({:take, key, cost}, _from, %{buckets: buckets} = state) do
    now = System.monotonic_time(:millisecond)
    bucket = refill(Map.get(buckets, key, %{tokens: state.capacity * 1.0, updated: now}), now, state)

    if bucket.tokens >= cost do
      bucket = %{bucket | tokens: bucket.tokens - cost}
      {:reply, {:ok, trunc(bucket.tokens)}, put_in(state, [:buckets, key], bucket)}
    else
      wait = ceil((cost - bucket.tokens) / state.rate * 1000)
      {:reply, {:error, {:wait, wait}}, %{state | buckets: Map.put(buckets, key, bucket), refused: state.refused + 1}}
    end
  end

  def handle_call(:stats, _from, state) do
    reply = %{keys: map_size(state.buckets), refused: state.refused, capacity: state.capacity}
    {:reply, reply, state}
  end

  @impl true
  def handle_info(:sweep, state) do
    now = System.monotonic_time(:millisecond)
    full_after = ceil(state.capacity / state.rate * 1000)

    kept =
      for {key, %{updated: t} = b} <- state.buckets, now - t < full_after, into: %{} do
        {key, b}
      end

    dropped = map_size(state.buckets) - map_size(kept)
    if dropped > 0, do: Logger.debug(fn -> "swept #{dropped} idle bucket(s) 🧹" end)
    Process.send_after(self(), :sweep, @sweep_every)
    {:noreply, %{state | buckets: kept}}
  end

  def handle_info(msg, state) do
    Logger.warning("unexpected message: #{inspect(msg, pretty: true, limit: 5)}")
    {:noreply, state}
  end

  # ---------------------------------------------------------------------------
  # Helpers
  # ---------------------------------------------------------------------------

  defp refill(%{tokens: tokens, updated: then} = bucket, now, %{capacity: cap, rate: rate}) do
    %{bucket | tokens: min(cap * 1.0, tokens + (now - then) / 1000 * rate), updated: now}
  end

  defp normalize(key) do
    key = key |> String.trim() |> :unicode.characters_to_nfc_binary()

    case Regex.named_captures(@key_pattern, key) do
      %{"scope" => scope, "id" => id} -> {:ok, "#{scope}:#{String.downcase(id)}"}
      nil -> {:error, :bad_key}
    end
  end

  deflimit :webhook, capacity: 10, rate: 0.5
  deflimit :search, capacity: 120, rate: 4.0

  @sql ~S"""
  INSERT INTO refused_requests (key, at, wait_ms)
  VALUES ($1, now(), $2)
  ON CONFLICT DO NOTHING; -- #{not interpolated in ~S}
  """
  def sql, do: @sql

  @help_text "The limiter keeps one bucket per client key and refills it continuously; a client that sends a burst larger than its bucket is refused until enough time passes for the tokens it needs, and a bucket that has sat full and unused for longer than a sweep interval is dropped from memory to keep the table small."
  def help, do: @help_text
end
