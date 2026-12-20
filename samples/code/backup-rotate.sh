#!/bin/sh
# backup-rotate.sh: nightly backup with rotation for the fictional
# Fernhill Community Library's catalog server.
#
# POSIX sh only: no arrays, no [[ ]], no local, no $'...' quoting.
# Usage: backup-rotate.sh [-n] [-k KEEP] [-d DEST] SOURCE...

set -eu

PROG=${0##*/}
VERSION='1.6.2'
KEEP=14
DEST=${BACKUP_DEST:-/var/backups/fernhill}
DRY_RUN=0
STAMP=$(date -u '+%Y%m%dT%H%M%SZ')
LOG=${TMPDIR:-/tmp}/${PROG%.sh}.$$.log
: "${PGDATABASE:=catalog}" "${PGUSER:=backup}"

usage() {
	cat <<EOF
$PROG $VERSION: back up SOURCE folders to $DEST and keep the last $KEEP.

Usage: $PROG [-n] [-k KEEP] [-d DEST] SOURCE...
  -n        dry run: print what would happen
  -k KEEP   archives to keep per source (default $KEEP)
  -d DEST   destination folder (default \$BACKUP_DEST or $DEST)
EOF
}

log() {
	# A timestamp, the level, then the message; $* keeps the words together.
	printf '%s [%s] %s\n' "$(date '+%H:%M:%S')" "$1" "$(shift; printf '%s' "$*")" | tee -a "$LOG" >&2
}

die() { log ERROR "$*"; exit 1; }

run() {
	if [ "$DRY_RUN" -eq 1 ]; then
		printf 'would run:'; printf ' %s' "$@"; printf '\n'
	else
		"$@"
	fi
}

cleanup() {
	status=$?
	[ -f "$LOG" ] && [ "$status" -eq 0 ] && rm -f -- "$LOG"
	[ "$status" -ne 0 ] && printf '%s: failed with status %d, log kept at %s\n' "$PROG" "$status" "$LOG" >&2
	exit "$status"
}
trap cleanup EXIT
trap 'log WARN "interrupted"; exit 130' INT TERM HUP

while getopts ':nk:d:hV' opt; do
	case $opt in
		n) DRY_RUN=1 ;;
		k) case $OPTARG in
			   ''|*[!0-9]*) die "-k needs a whole number, got '$OPTARG'" ;;
			   *) KEEP=$OPTARG ;;
		   esac ;;
		d) DEST=$OPTARG ;;
		h) usage; exit 0 ;;
		V) echo "$PROG $VERSION"; exit 0 ;;
		:) die "-$OPTARG needs a value" ;;
		\?) usage >&2; die "unknown option -$OPTARG" ;;
	esac
done
shift $((OPTIND - 1))

[ $# -gt 0 ] || { usage >&2; exit 2; }
command -v tar >/dev/null 2>&1 || die "tar is not installed"

run mkdir -p -- "$DEST"

# Dump the catalog database first. The heredoc is quoted ('SQL'), so the
# shell leaves $1 and backslashes alone; psql sees them as written.
dump_catalog() {
	out=$DEST/catalog-$STAMP.sql.gz
	log INFO "dumping database $PGDATABASE to $out"
	if [ "$DRY_RUN" -eq 1 ]; then
		echo "would dump $PGDATABASE"
		return 0
	fi
	psql -X -q -v ON_ERROR_STOP=1 -d "$PGDATABASE" <<'SQL' | gzip -9 >"$out"
\set QUIET on
\pset format unaligned
SELECT 'loans' AS tbl, count(*) FROM loans WHERE returned_at IS NULL
UNION ALL
SELECT 'holds', count(*) FROM holds WHERE expires_at > now();
COPY (SELECT id, title, author, isbn, shelf FROM books ORDER BY id) TO STDOUT WITH (FORMAT csv, HEADER true);
SQL
}

# Archive one folder. Names with spaces, quotes and non-Latin letters must
# survive: "Children's Corner", "中文图书", "ספרי ילדים".
archive() {
	src=$1
	[ -d "$src" ] || { log WARN "skipping $src: not a folder"; return 0; }
	name=$(basename -- "$src" | tr -c 'A-Za-z0-9._\n-' '_')
	out=$DEST/$name-$STAMP.tar.gz
	log INFO "archiving '$src' to $out"
	run tar -C "$(dirname -- "$src")" -czf "$out" -- "$(basename -- "$src")"
	rotate "$name"
}

# Keep the newest $KEEP archives for one name; ls sorts the timestamps.
rotate() {
	count=0
	# shellcheck disable=SC2012
	ls -1 "$DEST" 2>/dev/null | grep -E "^$1-[0-9]{8}T[0-9]{6}Z\.tar\.gz\$" | sort -r |
	while IFS= read -r file; do
		count=$((count + 1))
		if [ "$count" -gt "$KEEP" ]; then
			log INFO "removing old archive $file"
			run rm -f -- "$DEST/$file"
		fi
	done
}

dump_catalog || log WARN "database dump failed; continuing with files"

failed=0
for src in "$@"; do
	archive "$src" || failed=$((failed + 1))
done

total=$(du -sk "$DEST" 2>/dev/null | cut -f1)
# An unquoted heredoc: $vars and $(commands) expand, \$ stays a dollar sign.
cat <<REPORT | tee -a "$LOG"
Fernhill backup report, $(date -u '+%Y-%m-%d %H:%M UTC')
  sources:  $#
  failed:   $failed
  kept:     $KEEP per source
  size:     ${total:-0} KiB in $DEST
  cost:     \$0.00 (local disk)
  notes:    Grüße aus Fernhill · 图书馆备份完成 · 백업 완료 ✅
REPORT

# A long line on purpose: the mail command's arguments are built inline so the whole notification is one command a cron job can log verbatim.
[ "$failed" -eq 0 ] || { [ -n "${MAILTO:-}" ] && printf 'Subject: [%s] backup had %d failure(s)\n\nThe nightly backup of the Fernhill catalog server finished with %d failed source(s) out of %d; the log is attached below and kept at %s on the server.\n\n%s\n' "$PROG" "$failed" "$failed" "$#" "$LOG" "$(tail -n 40 "$LOG")" | sendmail "$MAILTO"; exit 1; }
