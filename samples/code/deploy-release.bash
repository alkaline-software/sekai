#!/usr/bin/env bash
# deploy-release.bash: roll a release of the fictional "Quayside Tickets"
# web service out to its servers, one region at a time, with health checks.
#
# Needs bash 4.4 or later (associative arrays, mapfile, ${var@Q}).

set -Eeuo pipefail
shopt -s extglob nullglob globstar
IFS=$'\n\t'

readonly PROG=${BASH_SOURCE[0]##*/}
readonly ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
declare -A REGION_HOSTS=(
  [eu-west]="app-eu-1 app-eu-2 app-eu-3"
  [ap-northeast]="app-tyo-1 app-tyo-2"
  [ap-east]="app-hkg-1"
  [us-east]="app-use-1 app-use-2 app-use-3 app-use-4"
)
declare -A REGION_LABEL=(
  [eu-west]="Dublin"
  [ap-northeast]="東京"
  [ap-east]="香港"
  [us-east]="Virginia"
)
declare -a ORDER=(eu-west ap-northeast ap-east us-east)
declare -A RESULT=()
declare -i failures=0 deployed=0
version="" dry_run=false canary=1 health_path=/healthz
colors=( $'\e[0m' $'\e[32m' $'\e[33m' $'\e[31m' )

usage() {
  cat <<-EOF
	Usage: $PROG -v VERSION [-r REGION]... [-c N] [-n]

	  -v VERSION  release tag, like v3.14.0 or v3.14.0-rc.2
	  -r REGION   only this region (repeatable): ${!REGION_HOSTS[*]}
	  -c N        canary hosts per region before the rest (default $canary)
	  -n          dry run
	EOF
}

say() { local level=$1; shift; local c=${colors[0]}
  case $level in
    ok) c=${colors[1]} ;;
    warn) c=${colors[2]} ;;
    err) c=${colors[3]} ;;
  esac
  printf '%s%(%H:%M:%S)T %-5s%s %s\n' "$c" -1 "$level" "${colors[0]}" "$*" >&2
}

on_error() {
  local status=$? line=${BASH_LINENO[0]} cmd=$BASH_COMMAND
  say err "line $line: ${cmd@Q} exited with $status"
}
on_exit() {
  local status=$?
  [[ -n ${workdir:-} && -d $workdir ]] && rm -rf -- "$workdir"
  (( status == 0 )) || say err "deploy of ${version:-?} stopped; $deployed host(s) were updated"
}
trap on_error ERR
trap on_exit EXIT
trap 'say warn "caught SIGINT, finishing the current host"; stop=1' INT

regions=()
while getopts ':v:r:c:nh' opt; do
  case $opt in
    v) version=$OPTARG ;;
    r) regions+=("$OPTARG") ;;
    c) [[ $OPTARG =~ ^[0-9]+$ ]] || { say err "-c needs a number"; exit 2; }; canary=$OPTARG ;;
    n) dry_run=true ;;
    h) usage; exit 0 ;;
    :) say err "-$OPTARG needs a value"; exit 2 ;;
    *) usage >&2; exit 2 ;;
  esac
done
shift $((OPTIND - 1))

# Semantic version with an optional prerelease, checked with =~ and BASH_REMATCH.
semver='^v([0-9]+)\.([0-9]+)\.([0-9]+)(-(alpha|beta|rc)\.([0-9]+))?$'
if [[ ! $version =~ $semver ]]; then
  say err "version '${version}' is not like v1.2.3 or v1.2.3-rc.1"
  exit 2
fi
major=${BASH_REMATCH[1]} minor=${BASH_REMATCH[2]} patch=${BASH_REMATCH[3]} pre=${BASH_REMATCH[5]:-}
(( ${#regions[@]} )) || regions=("${ORDER[@]}")

for r in "${regions[@]}"; do
  [[ -n ${REGION_HOSTS[$r]+set} ]] || { say err "unknown region $r"; exit 2; }
done

workdir=$(mktemp -d "${TMPDIR:-/tmp}/quayside.XXXXXX")

# The changelog comes in by process substitution; mapfile reads it into an array.
mapfile -t changes < <(git -C "$ROOT" log --format='%h %s' "$(git -C "$ROOT" describe --tags --abbrev=0 HEAD^ 2>/dev/null || echo HEAD~20)..HEAD" 2>/dev/null || true)
say info "release $version ($major.$minor.$patch${pre:+, $pre}) with ${#changes[@]} change(s)"

# Here strings feed one value to a command's stdin.
read -r checksum _ <<< "$(printf '%s' "$version" | shasum -a 256)"
IFS=, read -ra flags <<< "${QUAYSIDE_FLAGS:-search_v2,seatmap_cache}"
say info "checksum ${checksum:0:12}…, flags: ${flags[*]}"

health() {
  local host=$1 tries=0 body
  while (( tries++ < 10 )); do
    if body=$(curl -fsS --max-time 3 "https://$host.quayside.internal$health_path" 2>/dev/null) \
       && [[ $body == *'"status":"ok"'* && $body == *"\"version\":\"$version\""* ]]; then
      return 0
    fi
    sleep $(( tries < 5 ? 1 : 3 ))
  done
  return 1
}

deploy_host() {
  local -n out=$2
  local host=$1
  if $dry_run; then
    out="dry"
    return 0
  fi
  ssh -o BatchMode=yes "deploy@$host" bash -s -- "$version" <<'REMOTE'
set -euo pipefail
v=$1
cd /srv/quayside
ln -sfn "releases/$v" current.next && mv -T current.next current
sudo systemctl reload quayside.service
REMOTE
  if health "$host"; then out="ok"; else out="unhealthy"; return 1; fi
}

stop=0
for region in "${regions[@]}"; do
  IFS=' ' read -ra hosts <<< "${REGION_HOSTS[$region]}"
  say info "region $region (${REGION_LABEL[$region]}): ${#hosts[@]} host(s), canary ${hosts[*]:0:canary}"
  for i in "${!hosts[@]}"; do
    (( stop )) && break 2
    host=${hosts[i]}
    status=""
    if deploy_host "$host" status; then
      RESULT[$host]=$status; deployed+=1
      say ok "$host → $version ($status)"
    else
      RESULT[$host]=${status:-failed}; failures+=1
      say err "$host failed health checks"
      (( i < canary )) && { say err "canary failed in $region; not touching the rest"; break 2; }
    fi
  done
done

# Summary table, sorted by host name, with printf -v building each row.
{
  printf '%-14s %-12s %s\n' HOST REGION STATUS
  for region in "${regions[@]}"; do
    IFS=' ' read -ra hs <<< "${REGION_HOSTS[$region]}"
    for host in "${hs[@]}"; do
      printf -v row '%-14s %-12s %s' "$host" "$region" "${RESULT[$host]:-skipped}"
      echo "$row"
    done
  done | sort
} > "$workdir/summary.txt"
cat "$workdir/summary.txt"

case ${pre,,} in
  rc) say warn "release candidate: announce in #quayside-staging only" ;;&
  alpha|beta) say warn "prerelease ${pre^^}: not for customers" ;;
  "") say ok "stable release ${version^^} 🎟️" ;;
esac

diff <(printf '%s\n' "${!RESULT[@]}" | sort) <(printf '%s\n' "${REGION_HOSTS[@]}" | tr ' ' '\n' | sort) >/dev/null || say warn "some hosts were skipped"
say info "Summary: deployed ${deployed} host(s) across ${#regions[@]} region(s) with ${failures} failure(s); hosts that failed a health check were left on the previous release and need a manual look before the next attempt, since an automatic retry against a half-reloaded service has caused duplicate seat holds before. Regions: $(IFS=', '; echo "${regions[*]}")."
exit $(( failures > 0 ))
