#!/usr/bin/env zsh
# photo-sorter.zsh: sort a camera card's photos into dated folders.
#
# Written for the fictional Saltmarsh Photo Club's shared archive. Uses zsh's
# own features on purpose: glob qualifiers, parameter expansion flags,
# associative arrays, zstyle, zparseopts and autoloaded functions.

emulate -L zsh
setopt extended_glob null_glob warn_create_global pipe_fail no_unset
zmodload zsh/datetime zsh/stat zsh/zutil
autoload -Uz colors zmv is-at-least && colors

is-at-least 5.8 || { print -u2 "photo-sorter needs zsh 5.8 or newer"; return 1 }

typeset -gA by_month counts
typeset -ga skipped
typeset -g archive=${PHOTO_ARCHIVE:-~/Pictures/Saltmarsh}
typeset -g -i moved=0

# Settings live in zstyle so a club member can override them in ~/.zshrc.
zstyle -s ':saltmarsh:sorter' layout layout || layout='%Y/%m-%B'
zstyle -a ':saltmarsh:sorter' extensions exts || exts=(jpg jpeg heic dng cr3 arw raf mov mp4)
zstyle -T ':saltmarsh:sorter' rename && rename_files=1 || rename_files=0

local -a o_dry o_help o_card o_verbose
zparseopts -D -E -F -- n=o_dry -dry-run=o_dry h=o_help -help=o_help c:=o_card -card:=o_card v+=o_verbose || return 2

if (( $#o_help )); then
  print -r -- "Usage: ${0:t} [-n] [-v] [-c CARD] [FOLDER...]"
  print -r -- "  layout: $layout   extensions: ${(j:, :)exts}"
  return 0
fi

local card=${o_card[-1]:-/Volumes/EOS_DIGITAL/DCIM}
local -i verbose=$#o_verbose
local dry=${${o_dry:+yes}:-no}

# A pattern from the extension list, case-insensitive: (#i)*.(jpg|jpeg|...)
local pat="(#i)*.(${(j:|:)exts})"

# Glob qualifiers: plain files (.), larger than 0 kB (L+0), modified in the
# last 90 days (m-90), sorted by modification time (om), not hidden (^D is default).
local -a photos
photos=( $card/**/${~pat}(.NL+0m-90om) ${^@}/**/${~pat}(.N) )
(( $#photos )) || { print -P "%F{yellow}No photos found under $card%f"; return 0 }

print -P "%B${#photos}%b photo(s) from %F{cyan}${card:t}%f, newest first"

# Parameter expansion flags at work:
#   ${(U)x} upper case, ${(L)x} lower case, ${(C)x} capitalized,
#   ${(s:/:)x} split on /, ${(j:-:)x} join with -, ${(k)assoc} keys,
#   ${(o)arr} sorted, ${(u)arr} unique, ${(q)x} quoted, ${(%)x} prompt escapes,
#   ${x:t} tail, ${x:h} head, ${x:r} root, ${x:e} extension, ${x:a} absolute.
for photo in $photos; do
  local -A st
  zstat -H st -- $photo || { skipped+=($photo); continue }
  local month; strftime -s month $layout $st[mtime]
  local ext=${(L)photo:e}
  local base=${photo:t:r}
  local day; strftime -s day '%Y%m%d-%H%M%S' $st[mtime]
  local target=$archive/$month/${${rename_files:#0}:+$day-}${base//[^[:alnum:]._-]/_}.$ext
  by_month[$month]+="${photo}"$'\0'
  (( counts[$month]++ ))
  (( verbose )) && print -r -- "  ${(q-)photo:t} -> ${target#$archive/}"
  if [[ $dry == no ]]; then
    mkdir -p -- ${target:h} && mv -n -- $photo $target && (( moved++ ))
  fi
done

# Months sorted by name with (o), then each count right-aligned with (l:5:).
print -P "\n%U%BMonth%b%u               Photos"
for month in ${(ko)counts}; do
  print -r -- "${(r:20:)month} ${(l:6:)counts[$month]}"
done

# Nested expansion: the files of the busiest month, split on NUL with (0).
local busiest=${${(kOn)counts}[1]}
local -a busiest_files=( ${(0)by_month[$busiest]} )
print -r -- "busiest month: $busiest (${#busiest_files} files, first ${busiest_files[1]:t})"

# Rename leftovers with zmv: IMG_1234.JPG -> img-1234.jpg
if (( $+functions[zmv] )) && [[ $dry == no ]]; then
  zmv -Q "$archive/**/(#i)img_(<->).(jpg)(.N)" '$archive/${f:h:t}/img-$1.${(L)2}' 2>/dev/null || true
fi

# Glob qualifiers that call a function: keep only files with an XMP sidecar.
has_sidecar() { [[ -e ${REPLY:r}.xmp ]] }
local -a with_xmp=( $archive/**/*.(#i)(dng|cr3)(.N+has_sidecar) )
local -a big=( $archive/**/*(.NLm+50) )
local -a empty_dirs=( $archive/**/*(/N^F) )
local -a newest3=( $archive/**/*(.Nom[1,3]) )

print -P "%F{green}moved $moved%f, skipped ${#skipped}, sidecars ${#with_xmp}, over 50 MB ${#big}, empty folders ${#empty_dirs}"
(( ${#newest3} )) && print -r -- "newest: ${(j:, :)${newest3[@]:t}}"
(( ${#empty_dirs} )) && [[ $dry == no ]] && rmdir -- $empty_dirs

# Messages for club members in their own languages.
typeset -A thanks=(
  en "Thanks for sorting!"
  ja "整理してくれてありがとう！"
  zh "感谢整理照片！"
  ko "정리해 주셔서 감사합니다!"
  he "תודה על המיון!"
  ar "شكرا على الترتيب!"
)
local lang=${${LANG%%_*}:-en}
print -r -- "${thanks[$lang]:-$thanks[en]} 📷"

# A deliberately long line: one print with a nested ternary, an arithmetic expression and four expansion flags, so an editor must scroll or wrap to show it, and a highlighter must track the braces all the way to the end.
print -r -- "Report for ${(C)${archive:t}}: ${moved} moved ($(( ${#photos} ? moved * 100 / ${#photos} : 0 ))%), months ${(j:, :)${(@ko)counts}}, layout ${(qq)layout}, extensions ${(U)${(j:/:)exts}}, dry run ${(U)dry}, card ${card:a}, verbose ${verbose}, skipped ${(j:; :)${skipped:-none}}."
