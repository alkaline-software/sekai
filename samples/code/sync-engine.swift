//
//  sync-engine.swift
//  Fieldnotes
//
//  An actor that syncs notes with a server: async/await, structured
//  concurrency, result builders, property wrappers and pattern matching.
//

import Foundation

/* Swift block comments nest: /* this inner comment */ is still inside. */

// MARK: - Model

/// A note as stored on disk and on the server.
public struct Note: Codable, Hashable, Sendable, Identifiable {
    public let id: UUID
    public var title: String
    public var body: String
    public var tags: Set<String>
    public var modified: Date
    public var revision: Int

    enum CodingKeys: String, CodingKey {
        case id, title, body, tags
        case modified = "modified_at"
        case revision = "rev"
    }
}

public enum SyncError: Error, CustomStringConvertible {
    case offline
    case conflict(local: Note, remote: Note)
    case http(status: Int, message: String?)
    case decoding(underlying: any Error)

    public var description: String {
        switch self {
        case .offline:
            return "No connection; changes are kept and sent later."
        case let .conflict(local, remote) where local.body == remote.body:
            return "Only metadata differs for “\(local.title)”."
        case .conflict(let local, _):
            return "“\(local.title)” was changed on two devices."
        case .http(let status, _) where (500..<600).contains(status):
            return "The server had a problem (\(status)). Retrying."
        case .http(let status, let message?):
            return "HTTP \(status): \(message)"
        case .http(let status, nil):
            return "HTTP \(status)"
        case .decoding(let error):
            return "Could not read the server's reply: \(error.localizedDescription)"
        }
    }
}

// MARK: - A property wrapper that clamps

@propertyWrapper
public struct Clamped<Value: Comparable> {
    private var value: Value
    private let range: ClosedRange<Value>

    public init(wrappedValue: Value, _ range: ClosedRange<Value>) {
        self.range = range
        self.value = min(max(wrappedValue, range.lowerBound), range.upperBound)
    }

    public var wrappedValue: Value {
        get { value }
        set { value = min(max(newValue, range.lowerBound), range.upperBound) }
    }
}

public struct SyncSettings {
    @Clamped(1...20) public var batchSize: Int = 8
    @Clamped(0.5...60) public var retryDelay: Double = 2
    public var endpoint = URL(string: "https://sync.fieldnotes.example/v2")!
    public init() {}
}

// MARK: - A result builder for SQL

@resultBuilder
enum SQLBuilder {
    static func buildBlock(_ parts: String...) -> String { parts.joined(separator: "\n") }
    static func buildOptional(_ part: String?) -> String { part ?? "" }
    static func buildEither(first: String) -> String { first }
    static func buildEither(second: String) -> String { second }
}

func query(@SQLBuilder _ make: () -> String) -> String { make() }

func pendingNotesSQL(since revision: Int?, tag: String?) -> String {
    query {
        "SELECT id, title, body, rev, modified_at FROM notes"
        if let revision {
            "WHERE rev > \(revision)"
        } else {
            "WHERE dirty = 1"
        }
        if let tag {
            "AND id IN (SELECT note_id FROM note_tags WHERE tag = '\(tag.replacingOccurrences(of: "'", with: "''"))')"
        }
        "ORDER BY modified_at ASC;"
    }
}

// MARK: - The engine

public protocol Transport: Sendable {
    func push(_ notes: [Note]) async throws -> [Note]
    func pull(after revision: Int) async throws -> [Note]
}

public actor SyncEngine<T: Transport> {
    private let transport: T
    private var settings: SyncSettings
    private var local: [UUID: Note] = [:]
    private(set) var lastRevision = 0
    private var inFlight: Task<Int, any Error>?

    public init(transport: T, settings: SyncSettings = .init()) {
        self.transport = transport
        self.settings = settings
    }

    public func upsert(_ note: Note) { local[note.id] = note }

    /// Push dirty notes in batches, pull the rest, return how many changed.
    @discardableResult
    public func sync() async throws -> Int {
        if let inFlight { return try await inFlight.value }
        let task = Task.detached { [settings, transport] () async throws -> Int in
            let dirty = await self.dirtyNotes()
            let batches = stride(from: 0, to: dirty.count, by: settings.batchSize).map {
                Array(dirty[$0..<min($0 + settings.batchSize, dirty.count)])
            }
            let pushed = try await withThrowingTaskGroup(of: [Note].self, returning: Int.self) { group in
                for batch in batches {
                    group.addTask { try await transport.push(batch) }
                }
                return try await group.reduce(0) { $0 + $1.count }
            }
            let pulled = try await transport.pull(after: await self.lastRevision)
            await self.merge(pulled)
            return pushed + pulled.count
        }
        inFlight = task
        defer { inFlight = nil }
        return try await task.value
    }

    private func dirtyNotes() -> [Note] {
        local.values.filter { $0.revision > lastRevision }.sorted { $0.modified < $1.modified }
    }

    private func merge(_ remote: [Note]) {
        for note in remote {
            switch (local[note.id], note) {
            case (nil, let incoming):
                local[incoming.id] = incoming
            case (let mine?, let theirs) where theirs.revision > mine.revision:
                local[theirs.id] = theirs
            case (let mine?, _) where mine.tags.contains("pinned"):
                continue
            default:
                break
            }
            lastRevision = max(lastRevision, note.revision)
        }
    }
}

// MARK: - Strings that test the editor

let multiline = """
    Field notes, Tuesday
      - Saw 3 herons by the reservoir 🐦
      - 鷺を三羽見た / 왜가리 세 마리 / رأيت ثلاثة مالك الحزين
    Interpolation keeps working: \(Date.now.formatted(.dateTime.year()))
    A line that keeps going \
    on the next source line without a break.
    """

let rawRegexSource = #"^(?<date>\d{4}-\d{2}-\d{2})\s+"(?<title>[^"]+)"\s*$"#
let rawWithInterpolation = #"Raw, but \#(multiline.count) is still interpolated; \(this) is not."#
let rawMultiline = ##"""
    A raw block: "quotes", \n stays two characters, and "#" does not end it.
    """##
let titleRegex = #/^(?<date>\d{4}-\d{2}-\d{2})\s+(?<title>.+)$/#
let escapes = "tab\t nul\0 quote\" apostrophe\' backslash\\ scalar \u{1F30F} \u{5E16}"
let 世界 = "world"; let café = "☕"
let longLine = "This is a deliberately long line, the kind that comes from a pasted API error or a generated fixture, which a soft-wrapping editor has to break somewhere sensible without losing track of the column, the cursor, or the selection when the window is narrow: {\"code\":\"RATE_LIMITED\",\"retry_after\":12}"
