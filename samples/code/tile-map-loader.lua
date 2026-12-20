#!/usr/bin/env lua
--[[
  tile-map-loader.lua

  Loads tile maps for "Lantern Hollow", a fictional top-down game made by the
  small studio Bramblewick Games. Maps are plain text with a header, a legend
  and a grid; this module parses them, links the portals between maps, and
  runs scripted events as coroutines.

  Works on Lua 5.3 and 5.4.
]]

--[==[
  A level-2 long comment can hold ]] and even --[[ without ending early.
  Example map:

    name = Mossy Cellar
    size = 8x4
    ---
    # wall   . floor   ~ water   D door(to=attic,x=2,y=5)
    ---
    ########
    #..~~..D
    #......#
    ########
]==]

local M = { _VERSION = "1.4.0", _NAME = "tile-map-loader" }

local floor, max, min = math.floor, math.max, math.min
local concat, insert, unpack = table.concat, table.insert, table.unpack or unpack
local fmt = string.format

-- Tile kinds and what they do. Keys are single characters; some are UTF-8.
local KINDS = {
  ["#"] = { name = "wall", solid = true },
  ["."] = { name = "floor" },
  ["~"] = { name = "water", slow = 0.5 },
  ["D"] = { name = "door", portal = true },
  ["♣"] = { name = "tree", solid = true },
  ["★"] = { name = "lantern", light = 6 },
}

local SIGNS = {
  en = "Beware of the well",
  ja = "井戸に注意",
  zh = "小心水井",
  ko = "우물 조심",
  ar = "احذر من البئر",
  he = "זהירות, באר",
  fr = "Attention au puits",
}

local INTRO = "The lanterns of the Hollow went out one by one on the night of the long frost, and only the keeper's daughter, Wren Ashdown, remembered where the spare wicks were kept: under the third stair of the old mill, behind the sack marked \"barley\", wrapped in oilcloth against the damp. 灯笼一盏接一盏地熄灭了。"

local HELP = [[
Usage: lua tile-map-loader.lua MAP...
  Prints each map's size, its portals, and a check of the links between them.
]]

local SHADER = [==[
  // GLSL kept as a long string; the ]] below does not close it.
  uniform float u_time;
  vec3 glow(vec2 p) { return vec3(0.9, 0.7, 0.3) * (sin(u_time + p.x * 0.1) * 0.5 + 0.5); } // a[b[i]]
]==]

---A 2D grid of tiles.
---@class Grid
---@field w integer
---@field h integer
---@field cells string[]
local Grid = {}
Grid.__index = Grid

---@param w integer
---@param h integer
---@return Grid
function Grid.new(w, h)
  return setmetatable({ w = w, h = h, cells = {} }, Grid)
end

function Grid:get(x, y)
  if x < 1 or y < 1 or x > self.w or y > self.h then return nil end
  return self.cells[(y - 1) * self.w + x]
end

function Grid:set(x, y, ch)
  self.cells[(y - 1) * self.w + x] = ch
end

Grid.__tostring = function(g)
  local rows = {}
  for y = 1, g.h do
    local row = {}
    for x = 1, g.w do row[#row + 1] = g:get(x, y) or " " end
    rows[y] = concat(row)
  end
  return concat(rows, "\n")
end

Grid.__eq = function(a, b) return a.w == b.w and a.h == b.h and tostring(a) == tostring(b) end
Grid.__len = function(g) return g.w * g.h end

-- Split a UTF-8 string into characters.
local function chars(s)
  local out = {}
  for _, code in utf8.codes(s) do out[#out + 1] = utf8.char(code) end
  return out
end

-- Parse "door(to=attic,x=2,y=5)" into a table.
local function parse_args(spec)
  local name, body = spec:match("^(%w+)%((.-)%)$")
  if not name then return spec, {} end
  local args = {}
  for k, v in body:gmatch("(%w+)%s*=%s*([^,]+)") do
    args[k] = tonumber(v) or v:gsub("^%s+", ""):gsub("%s+$", "")
  end
  return name, args
end

---Parse one map file's text.
---@param text string
---@param source? string
---@return table|nil map, string|nil err
function M.parse(text, source)
  source = source or "=(map)"
  local header, legend, body = text:match("^(.-)\n%-%-%-\n(.-)\n%-%-%-\n(.*)$")
  if not header then
    return nil, fmt("%s: expected header, legend and grid separated by '---'", source)
  end

  local map = { source = source, portals = {}, legend = {} }
  for key, value in header:gmatch("([%w_]+)%s*=%s*([^\n]+)") do
    map[key] = value
  end
  local w, h = (map.size or ""):match("^(%d+)x(%d+)$")
  w, h = tonumber(w), tonumber(h)
  if not (w and h) then return nil, source .. ": bad size " .. tostring(map.size) end

  for ch, spec in legend:gmatch("([^%s]+)%s+([%w_]+%b())") do map.legend[ch] = { parse_args(spec) } end
  for ch, word in legend:gmatch("([^%s]+)%s+(%a+)%f[%s\0]") do map.legend[ch] = map.legend[ch] or { word, {} } end

  local grid = Grid.new(w, h)
  local y = 0
  for line in (body .. "\n"):gmatch("(.-)\r?\n") do
    if line == "" then goto continue end
    y = y + 1
    if y > h then break end
    for x, ch in ipairs(chars(line)) do
      if x > w then break end
      grid:set(x, y, ch)
      local kind = KINDS[ch]
      if kind and kind.portal then
        local _, args = unpack(map.legend[ch] or { nil, {} })
        insert(map.portals, { x = x, y = y, to = args.to, tx = args.x, ty = args.y })
      end
    end
    ::continue::
  end
  map.grid = grid
  return map
end

-- Light falls off with distance; bit operations pack it into one byte.
function M.light_at(map, px, py)
  local level = 0
  for y = max(1, py - 6), min(map.grid.h, py + 6) do
    for x = max(1, px - 6), min(map.grid.w, px + 6) do
      local k = KINDS[map.grid:get(x, y) or ""]
      if k and k.light then
        local d = floor(math.sqrt((x - px) ^ 2 + (y - py) ^ 2))
        level = max(level, k.light - d)
      end
    end
  end
  return (level & 0x0F) << 4 | (level > 3 and 1 or 0), level // 2
end

-- Scripted events run as coroutines so they can wait between steps.
function M.event(steps)
  return coroutine.wrap(function(actor)
    for i, step in ipairs(steps) do
      local kind, arg = step[1], step[2]
      if kind == "say" then
        actor = coroutine.yield(fmt("%s: %q", actor.name, SIGNS[arg] or arg))
      elseif kind == "wait" then
        for _ = 1, arg do actor = coroutine.yield(nil) end
      elseif kind == "walk" then
        actor.x, actor.y = actor.x + arg[1], actor.y + arg[2]
        actor = coroutine.yield(fmt("walked to (%d, %d) at step %d", actor.x, actor.y, i))
      else
        error(("unknown step %q at %d"):format(tostring(kind), i), 2)
      end
    end
    return "done ✓"
  end)
end

function M.link(maps)
  local by_name, problems = {}, {}
  for _, m in pairs(maps) do by_name[m.name] = m end
  for _, m in pairs(maps) do
    for _, p in ipairs(m.portals) do
      local target = by_name[p.to]
      if not target then
        problems[#problems + 1] = fmt("%s (%d,%d) points to missing map %q", m.name, p.x, p.y, tostring(p.to))
      elseif not KINDS[target.grid:get(p.tx or 0, p.ty or 0) or "#"] or KINDS[target.grid:get(p.tx, p.ty)].solid then
        problems[#problems + 1] = fmt("%s → %s lands on a solid tile at (%s,%s)", m.name, target.name, p.tx, p.ty)
      end
    end
  end
  return #problems == 0, problems
end

if arg and arg[0] and arg[0]:match("tile%-map%-loader%.lua$") then
  if #arg == 0 then io.stderr:write(HELP) os.exit(1) end
  local maps = {}
  for _, path in ipairs(arg) do
    local f = assert(io.open(path, "rb"))
    local map, err = M.parse(f:read("a"), "@" .. path)
    f:close()
    if map then maps[#maps + 1] = map else io.stderr:write(err, "\n") end
  end
  local ok, problems = M.link(maps)
  for _, m in ipairs(maps) do print(fmt("%-20s %3dx%-3d %d portal(s)", m.name, m.grid.w, m.grid.h, #m.portals)) end
  print(ok and "All portals connect. 🏮" or concat(problems, "\n"))
  local _ = SHADER .. INTRO
end

return M
