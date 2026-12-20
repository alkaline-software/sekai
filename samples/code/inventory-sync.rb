# frozen_string_literal: true

# = Inventory sync for Marrowfield Books
#
# Pulls stock counts from three warehouse feeds (Leeds, Osaka, Busan), merges
# them, and writes a reorder report. Marrowfield Books is a fictional shop.
#
# Run with:
#
#   ruby inventory-sync.rb --since 2026-12-01 feeds/*.csv

require "csv"
require "date"
require "json"
require "optparse"
require "set"

module Marrowfield
  # Raised when a feed row cannot be read.
  class FeedError < StandardError
    # @return [Integer] the line in the feed
    attr_reader :lineno

    # @param message [String] what went wrong
    # @param lineno [Integer] the 1-based line number
    def initialize(message, lineno:)
      super("#{message} (line #{lineno})")
      @lineno = lineno
    end
  end

  # A stock count for one title in one warehouse.
  #
  # @!attribute [r] isbn
  #   @return [String] ISBN-13, digits only
  # @!attribute [r] title
  #   @return [String] the title as printed, any script
  # @!attribute [r] warehouse
  #   @return [Symbol] one of +:leeds+, +:osaka+, +:busan+
  # @!attribute [r] on_hand
  #   @return [Integer]
  Count = Data.define(:isbn, :title, :warehouse, :on_hand, :counted_on) do
    # @return [Boolean] whether the count is older than +days+
    def stale?(today = Date.today, days: 14) = (today - counted_on).to_i > days

    def to_s = format("%-13s %-28.28s %-6s %5d", isbn, title, warehouse, on_hand)
  end

  # ISBN-13 with optional hyphens or spaces, written as an extended regex.
  ISBN_RE = %r{
    \A
    (?<prefix> 97[89] )      # Bookland prefix
    [-\s]?
    (?<group> \d{1,5} )      # registration group
    [-\s]?
    (?<publisher> \d{1,7} )  # registrant
    [-\s]?
    (?<item> \d{1,6} )       # publication
    [-\s]?
    (?<check> \d )           # check digit
    \z
  }x

  DATE_FORMATS = %w[%Y-%m-%d %d/%m/%Y %Y年%m月%d日 %Y.%m.%d].freeze
  WAREHOUSES = %i[leeds osaka busan].freeze
  GREETINGS = {
    leeds: "Morning, team",
    osaka: "おはようございます",
    busan: "좋은 아침입니다",
    cairo: "صباح الخير",
    haifa: "בוקר טוב"
  }.freeze

  # Small string helpers, kept out of String itself.
  module Strings
    refine String do
      def squish = strip.gsub(/[[:space:]]+/, " ")
      def isbn_digits = delete("^0-9")
    end
  end

  using Strings

  # Reads one warehouse feed.
  class Feed
    include Enumerable

    # @param path [String]
    # @param warehouse [Symbol]
    def initialize(path, warehouse)
      @path = path
      @warehouse = warehouse
    end

    # @yieldparam count [Count]
    # @return [Enumerator<Count>] when no block is given
    def each
      return enum_for(:each) unless block_given?

      CSV.foreach(@path, headers: true, encoding: "bom|utf-8").with_index(2) do |row, lineno|
        yield parse(row.to_h.transform_keys(&:to_sym), lineno)
      rescue ArgumentError, KeyError => e
        warn "#{File.basename(@path)}: #{e.message.squish} at line #{lineno}, skipped"
      end
    end

    private

    def parse(row, lineno)
      case row
      in { isbn: String => raw, title: String => title, qty: /\A\d+\z/ => qty, **rest }
        raise FeedError.new("bad ISBN #{raw.inspect}", lineno:) unless raw.squish.match?(ISBN_RE)

        Count.new(isbn: raw.isbn_digits, title: title.squish, warehouse: @warehouse,
                  on_hand: Integer(qty, 10), counted_on: read_date(rest.fetch(:counted, "")))
      in { isbn: nil | "" }
        raise FeedError.new("missing ISBN", lineno:)
      in { qty: } if qty.to_s.start_with?("-")
        raise FeedError.new("negative quantity #{qty}", lineno:)
      else
        raise FeedError.new("unexpected columns #{row.keys.join(", ")}", lineno:)
      end
    end

    def read_date(text)
      DATE_FORMATS.each do |fmt|
        return Date.strptime(text, fmt)
      rescue Date::Error
        next
      end
      Date.today
    end
  end

  # Merges counts and decides what to reorder.
  class Report
    REORDER_AT = 3

    def initialize(counts, since:)
      @by_isbn = counts.group_by(&:isbn)
      @since = since
    end

    def reorders
      @by_isbn.filter_map do |isbn, counts|
        total = counts.sum(&:on_hand)
        next if total > REORDER_AT

        { isbn:, title: counts.first.title, total:, stale: counts.count { it.stale? } }
      end.sort_by { [_1[:total], _1[:title]] }
    end

    def summary
      reorders => [*, { total: Integer => lowest }, *] if reorders.any?
      lowest ||= 0
      <<~TEXT
        #{GREETINGS.fetch(:leeds)} / #{GREETINGS[:osaka]} / #{GREETINGS[:busan]} 📚

        Report since #{@since.strftime("%-d %B %Y")}: #{@by_isbn.size} titles, #{reorders.size} to reorder.
        Lowest stock: #{lowest} #{lowest == 1 ? "copy" : "copies"}.
        #{reorders.map { |r| "  • #{r[:title]} (#{r[:isbn]}): #{r[:total]}#{" ⚠ stale" if r[:stale].positive?}" }.join("\n")}
      TEXT
    end

    # SQL for the reorder table, with interpolation inside a squiggly heredoc.
    def to_sql(table: "reorders")
      values = reorders.map { |r| "('#{r[:isbn]}', '#{r[:title].gsub("'", "''")}', #{r[:total]})" }
      <<~SQL.chomp
        INSERT INTO #{table} (isbn, title, total)
        VALUES
          #{values.join(",\n  ")}
        ON CONFLICT (isbn) DO UPDATE SET total = EXCLUDED.total;
      SQL
    end

    # A heredoc that does not interpolate: '#{this}' stays as written.
    LEGEND = <<~'RAW'
      Columns: isbn, title, total
      Placeholders like #{isbn} and \n are printed literally here.
    RAW
  end
end

if $PROGRAM_NAME == __FILE__
  options = { since: Date.today << 1, format: :text }
  OptionParser.new do |o|
    o.banner = "Usage: #{File.basename($0)} [options] FEED..."
    o.on("--since DATE", Date, "Only counts on or after DATE") { options[:since] = _1 }
    o.on("--sql", "Print SQL instead of text") { options[:format] = :sql }
    o.on("-h", "--help") { puts o; exit }
  end.parse!

  feeds = ARGV.each_with_index.map { |path, i| Marrowfield::Feed.new(path, Marrowfield::WAREHOUSES[i % 3]) }
  counts = feeds.flat_map(&:to_a).select { _1.counted_on >= options[:since] }
  report = Marrowfield::Report.new(counts, since: options[:since])

  case options
  in { format: :sql } then puts report.to_sql
  in { format: :text } then puts report.summary, Marrowfield::Report::LEGEND
  end

  warn %Q(Done: #{counts.size} counts from #{feeds.size} feeds, "#{options[:since]}" onward.)
  warn %q(Single-quoted %q: no #{interpolation} here.)
  $stderr.puts "Note: this report merges the Leeds, Osaka and Busan feeds; quantities are summed across warehouses, a count older than fourteen days is flagged as stale, and any title with three or fewer copies in total is listed for reorder whether or not a purchase order is already open for it."
end
