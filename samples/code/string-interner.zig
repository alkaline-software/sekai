//! string-interner.zig
//!
//! Interns strings into one arena so that equal strings share one id and
//! compare by integer. Written for Zig 0.13: comptime parameters, error
//! unions, defer and errdefer, tagged unions, and test blocks.

const std = @import("std");
const mem = std.mem;
const Allocator = mem.Allocator;
const assert = std.debug.assert;

/// What can go wrong while interning.
pub const InternError = error{
    /// The string is longer than `max_len` bytes.
    TooLong,
    /// The string is not valid UTF-8.
    InvalidUtf8,
} || Allocator.Error;

/// A string id. Ids are dense, starting at 0, so they index arrays.
pub const Id = enum(u32) {
    empty = 0,
    _,

    pub fn index(self: Id) u32 {
        return @intFromEnum(self);
    }
};

/// Builds an interner type for a given hash width and length limit.
pub fn Interner(comptime max_len: usize, comptime Hash: type) type {
    comptime {
        if (@typeInfo(Hash) != .Int) @compileError("Hash must be an integer type, got " ++ @typeName(Hash));
        if (max_len == 0) @compileError("max_len must be at least 1");
    }

    return struct {
        const Self = @This();

        arena: std.heap.ArenaAllocator,
        strings: std.ArrayListUnmanaged([]const u8) = .{},
        lookup: std.HashMapUnmanaged([]const u8, Id, Context, std.hash_map.default_max_load_percentage) = .{},
        bytes_used: usize = 0,

        const Context = struct {
            pub fn hash(_: Context, s: []const u8) u64 {
                const h: Hash = @truncate(std.hash.Wyhash.hash(0x5EC41, s));
                return @as(u64, h);
            }
            pub fn eql(_: Context, a: []const u8, b: []const u8) bool {
                return mem.eql(u8, a, b);
            }
        };

        pub fn init(backing: Allocator) InternError!Self {
            var self = Self{ .arena = std.heap.ArenaAllocator.init(backing) };
            errdefer self.arena.deinit();
            // Id 0 is always the empty string.
            try self.strings.append(self.arena.allocator(), "");
            try self.lookup.putContext(self.arena.allocator(), "", .empty, .{});
            return self;
        }

        pub fn deinit(self: *Self) void {
            self.arena.deinit(); // frees strings, lookup and every copy at once
            self.* = undefined;
        }

        pub fn intern(self: *Self, s: []const u8) InternError!Id {
            if (s.len > max_len) return error.TooLong;
            if (!std.unicode.utf8ValidateSlice(s)) return error.InvalidUtf8;

            const alloc = self.arena.allocator();
            const gop = try self.lookup.getOrPutContext(alloc, s, .{});
            if (gop.found_existing) return gop.value_ptr.*;
            errdefer _ = self.lookup.removeContext(s, .{});

            const copy = try alloc.dupe(u8, s);
            gop.key_ptr.* = copy; // point the key at our copy, not the caller's
            const id: Id = @enumFromInt(self.strings.items.len);
            try self.strings.append(alloc, copy);
            gop.value_ptr.* = id;
            self.bytes_used += copy.len;
            return id;
        }

        pub fn get(self: *const Self, id: Id) []const u8 {
            return self.strings.items[id.index()];
        }

        pub fn count(self: *const Self) usize {
            return self.strings.items.len;
        }
    };
}

/// A token from a toy lexer, to show a tagged union that holds ids.
pub const Token = union(enum) {
    ident: Id,
    number: f64,
    string: Id,
    punct: u8,
    eof,

    pub fn format(self: Token, comptime fmt: []const u8, options: std.fmt.FormatOptions, writer: anytype) !void {
        _ = fmt;
        _ = options;
        switch (self) {
            .ident => |id| try writer.print("ident#{d}", .{id.index()}),
            .number => |n| try writer.print("num({d:.3})", .{n}),
            .string => |id| try writer.print("str#{d}", .{id.index()}),
            .punct => |c| try writer.print("'{c}'", .{c}),
            .eof => try writer.writeAll("<eof>"),
        }
    }
};

/// Splits on ASCII whitespace and interns identifiers. Allocation of the
/// token list is the caller's; the interner owns the bytes.
pub fn lex(comptime I: type, interner: *I, gpa: Allocator, src: []const u8) ![]Token {
    var out = std.ArrayList(Token).init(gpa);
    errdefer out.deinit();

    var it = mem.tokenizeAny(u8, src, " \t\r\n");
    while (it.next()) |word| {
        const tok: Token = switch (word[0]) {
            '0'...'9' => .{ .number = std.fmt.parseFloat(f64, word) catch return error.BadNumber },
            '"' => .{ .string = try interner.intern(mem.trim(u8, word, "\"")) },
            '(', ')', '{', '}', ';', ',' => .{ .punct = word[0] },
            else => .{ .ident = try interner.intern(word) },
        };
        try out.append(tok);
    }
    try out.append(.eof);
    return out.toOwnedSlice();
}

const about = "intern 1.4.0: reads files of identifiers, interns each one into a single arena, and prints how many unique strings it found and how many bytes they took, which tells you whether a symbol table for your language server fits in the budget you gave it before you write the real one, and before the editor that hosts it runs out of memory";

const help_text =
    \\Usage: intern [options] <file>...
    \\
    \\  -n, --max-len <n>   refuse strings longer than n bytes (default 4096)
    \\  -q, --quiet         print only the count
    \\
    \\Strings may be any UTF-8: "世界", "세계", "عالم", "🌍".
    \\A backslash here is literal: C:\Users\fieldnotes\ and \n stay as typed.
;

pub fn main() !void {
    var gpa_state = std.heap.GeneralPurposeAllocator(.{}){};
    defer assert(gpa_state.deinit() == .ok);
    const gpa = gpa_state.allocator();

    const I = Interner(4096, u32);
    var interner = try I.init(gpa);
    defer interner.deinit();

    const tokens = try lex(I, &interner, gpa, "let greeting = \"こんにちは\" ; let count = 42.5 ; greeting ( count )");
    defer gpa.free(tokens);

    const stdout = std.io.getStdOut().writer();
    for (tokens) |t| try stdout.print("{} ", .{t});
    try stdout.print("\n{d} unique strings, {d} bytes\n\n{s}\n", .{ interner.count(), interner.bytes_used, help_text });
}

test "equal strings share an id" {
    var interner = try Interner(64, u32).init(std.testing.allocator);
    defer interner.deinit();

    const a = try interner.intern("ハーバー");
    const b = try interner.intern("ハーバー");
    const c = try interner.intern("harbor");
    try std.testing.expectEqual(a, b);
    try std.testing.expect(a != c);
    try std.testing.expectEqualStrings("ハーバー", interner.get(a));
    try std.testing.expectEqual(Id.empty, try interner.intern(""));
}

test "errors" {
    var interner = try Interner(4, u16).init(std.testing.allocator);
    defer interner.deinit();

    try std.testing.expectError(error.TooLong, interner.intern("too long"));
    try std.testing.expectError(error.InvalidUtf8, interner.intern("\xff\xfe"));
}

test "comptime evaluation" {
    const squares = comptime blk: {
        var arr: [8]u32 = undefined;
        for (&arr, 0..) |*slot, i| slot.* = @intCast(i * i);
        break :blk arr;
    };
    try std.testing.expectEqual(@as(u32, 49), squares[7]);
    try std.testing.expectEqualSlices(u8, "\x41\u{1F30F}\t\"\\", "A🌏\t\"\\");
}
