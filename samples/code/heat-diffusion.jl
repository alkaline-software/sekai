#=
heat-diffusion.jl

Two-dimensional heat diffusion on a plate with a hole, for the fictional
Kestrel Bay Materials Lab. Explicit finite differences, a small macro for
timing, and a report written with triple-quoted strings.

#= Block comments nest in Julia: this inner one does not end the outer. =#
Run with: julia --project heat-diffusion.jl 200 0.25
=#

module HeatDiffusion

using LinearAlgebra
using Printf
using Statistics: mean, std

export Plate, step!, simulate, @timed_section, report

"""
    Plate{T<:AbstractFloat}

A square plate of `n × n` cells with thermal diffusivity `α` (m²/s).

# Fields
- `u::Matrix{T}`: temperature in °C
- `mask::BitMatrix`: `true` where the plate has material
- `α::T`, `Δx::T`

# Examples
```jldoctest
julia> p = Plate(8; α = 1.1e-4);

julia> size(p.u)
(8, 8)
```
"""
struct Plate{T<:AbstractFloat}
    u::Matrix{T}
    mask::BitMatrix
    α::T
    Δx::T
end

function Plate(n::Integer; α::Real = 1.1e-4, Δx::Real = 1e-3, T::Type{<:AbstractFloat} = Float64, hole_radius = n ÷ 6)
    u = fill(T(20), n, n)
    c = (n + 1) / 2
    mask = BitMatrix([hypot(i - c, j - c) > hole_radius for i in 1:n, j in 1:n])
    Plate{T}(u, mask, T(α), T(Δx))
end

Base.size(p::Plate) = size(p.u)
Base.show(io::IO, p::Plate{T}) where {T} = print(io, "Plate{$T}($(size(p.u, 1))², α=$(p.α), mean=$(round(mean(p.u[p.mask]); digits = 2))°C)")

"""
    stable_Δt(p::Plate) -> Real

Largest stable time step for the explicit scheme: Δt ≤ Δx² / (4α).
"""
stable_Δt(p::Plate) = p.Δx^2 / (4p.α)

# A macro that times a block and prints its label, built with quote/esc.
macro timed_section(label, body)
    quote
        local t₀ = time_ns()
        local val = $(esc(body))
        local ms = (time_ns() - t₀) / 1e6
        @printf("%-24s %9.2f ms\n", $(esc(label)), ms)
        val
    end
end

# A macro that checks a condition and names the failing expression.
macro check(ex)
    msg = string(ex)
    :($(esc(ex)) || throw(ArgumentError("check failed: " * $msg)))
end

"""
    step!(p, Δt; edge = 100.0)

One explicit Euler step. The left edge is held at `edge` °C; the hole and the
other edges are insulated.
"""
function step!(p::Plate{T}, Δt::Real; edge::Real = 100.0) where {T}
    @check Δt <= stable_Δt(p) * (1 + eps(T))
    u, m = p.u, p.mask
    n = size(u, 1)
    r = T(p.α * Δt / p.Δx^2)
    new = copy(u)
    @inbounds for j in 2:n-1, i in 2:n-1
        m[i, j] || continue
        nb(a, b) = m[a, b] ? u[a, b] : u[i, j]
        new[i, j] = u[i, j] + r * (nb(i-1, j) + nb(i+1, j) + nb(i, j-1) + nb(i, j+1) - 4u[i, j])
    end
    new[:, 1] .= T(edge)
    new[.!m] .= T(NaN)
    copyto!(u, new)
    return p
end

function simulate(n::Int, steps::Int; fraction = 0.9)
    p = Plate(n)
    Δt = fraction * stable_Δt(p)
    history = Vector{Float64}(undef, steps)
    @timed_section "simulate $(n)×$(n)" begin
        for k in 1:steps
            step!(p, Δt)
            history[k] = mean(filter(!isnan, p.u))
        end
    end
    return p, history, Δt
end

const ∑ = sum
const LABELS = Dict(
    :en => "Mean temperature",
    :zh => "平均温度",
    :ja => "平均温度",
    :ko => "평균 온도",
    :ar => "متوسط درجة الحرارة",
    :he => "טמפרטורה ממוצעת",
    :de => "Mittlere Temperatur",
)

hottest(u) = argmax(x -> isnan(u[x]) ? -Inf : u[x], CartesianIndices(u))

function report(p::Plate, history, Δt; lang::Symbol = :en)
    label = get(LABELS, lang, LABELS[:en])
    hot = hottest(p.u)
    Δ = diff(history)
    sparkline = join(collect(" ▁▂▃▄▅▆▇█")[clamp(round(Int, 8 * (h - minimum(history)) / max(eps(), maximum(history) - minimum(history))) + 1, 1, 9)] for h in history[1:max(1, end ÷ 40):end])
    """
    ┌──────────────────────────────────────────────┐
    │ Kestrel Bay Materials Lab · run report        │
    └──────────────────────────────────────────────┘
    Plate:          $(p)
    Time step:      $(@sprintf("%.3e", Δt)) s ($(length(history)) steps, $(round(Δt * length(history); digits = 3)) s total)
    $(rpad(label * ":", 15)) $(round(history[end]; digits = 3)) °C
    Hottest cell:   $(Tuple(hot)) at $(round(p.u[hot]; digits = 2)) °C
    Largest rise:   $(round(maximum(Δ; init = 0.0); sigdigits = 3)) °C per step
    Energy check:   ∑u = $(round(∑(filter(!isnan, p.u)); digits = 1))
    Trend:          $sparkline
    Notes:          "Quotes" and \$dollars\$ are escaped; a raw string follows.
    """
end

const PATTERN = r"^run-(?<n>\d+)-(?<steps>\d+)\.csv$"i
const WINDOWS_DIR = raw"C:\lab\runs\plate \"A\""
const SQL = """
    INSERT INTO runs (plate_n, steps, dt, final_mean)
    VALUES (\$1, \$2, \$3, \$4)
    ON CONFLICT (plate_n, steps) DO NOTHING;
    """

parse_run(name) = (m = match(PATTERN, name); m === nothing ? nothing : (n = parse(Int, m[:n]), steps = parse(Int, m[:steps])))

end # module

if abspath(PROGRAM_FILE) == @__FILE__
    using .HeatDiffusion
    n = length(ARGS) ≥ 1 ? parse(Int, ARGS[1]) : 64
    frac = length(ARGS) ≥ 2 ? parse(Float64, ARGS[2]) : 0.9
    p, history, Δt = simulate(n, 4n; fraction = frac)
    println(report(p, history, Δt; lang = Symbol(get(ENV, "LAB_LANG", "en"))))
    println("This run used an explicit five-point stencil on a square plate with a circular hole at its center; the left edge was held at one hundred degrees, the other edges and the rim of the hole were insulated, and the time step was kept below the stability limit so the mean temperature should rise smoothly and never overshoot. 🔥")
end
