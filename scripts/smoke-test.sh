#!/usr/bin/env bash
# End-to-end smoke test of the Docker setup. Builds the image, starts a SEPARATE compose
# project (own project name, own data volume, own image tag, own host port), exercises the
# API, restarts the container and verifies that the data survived.
# It never touches the volume or the container of your regular `docker compose up`.
#
#   scripts/smoke-test.sh
#
# Environment:
#   SMOKE_PORT     host port for the test instance      [18787]
#   SMOKE_PROJECT  compose project name                 [giftkeeper-smoke]
#   KEEP=1         keep the test stack and its volume afterwards (for debugging)
#
# Requires: bash, curl, jq, docker (with the compose plugin).

set -euo pipefail

repo_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SMOKE_PORT="${SMOKE_PORT:-18787}"
SMOKE_PROJECT="${SMOKE_PROJECT:-giftkeeper-smoke}"
KEEP="${KEEP:-0}"
base="http://127.0.0.1:${SMOKE_PORT}"

export GIFTKEEPER_IMAGE="giftkeeper:smoke"
export GIFTKEEPER_CONTAINER_NAME="${SMOKE_PROJECT}"
export GIFTKEEPER_HOST_PORT="${SMOKE_PORT}"

compose() { docker compose -p "$SMOKE_PROJECT" -f "$repo_dir/compose.yaml" "$@"; }

for tool in docker curl jq; do
  command -v "$tool" >/dev/null 2>&1 || { echo "missing required tool: $tool" >&2; exit 2; }
done

tmp="$(mktemp -d)"
failures=0
cleanup() {
  local rc=$?
  rm -rf "$tmp"
  if [ "$KEEP" = "1" ]; then
    echo "KEEP=1: stack left running at $base (project $SMOKE_PROJECT); remove with:"
    echo "  GIFTKEEPER_IMAGE=$GIFTKEEPER_IMAGE GIFTKEEPER_CONTAINER_NAME=$GIFTKEEPER_CONTAINER_NAME docker compose -p $SMOKE_PROJECT -f $repo_dir/compose.yaml down -v"
  else
    echo "cleaning up (down -v)"
    compose down -v --remove-orphans >/dev/null 2>&1 || true
  fi
  exit "$rc"
}
trap cleanup EXIT

step() { printf '\n== %s\n' "$*"; }
ok() { printf '  ok   %s\n' "$*"; }
fail() { printf '  FAIL %s\n' "$*" >&2; failures=$((failures + 1)); }
die() { printf 'FATAL: %s\n' "$*" >&2; exit 1; }
# expect <description> <expected> <actual> – records a failure and continues
expect() {
  if [ "$2" = "$3" ]; then ok "$1"; else fail "$1 (expected '$2', got '$3')"; fi
}
# require <description> <expected> <actual> – aborts the run on mismatch
require() {
  if [ "$2" = "$3" ]; then ok "$1"; else die "$1 (expected '$2', got '$3')"; fi
}
# expect_contains <description> <haystack> <needle>
expect_contains() {
  case "$2" in *"$3"*) ok "$1" ;; *) fail "$1 (missing '$3' in '$2')" ;; esac
}

wait_healthy() {
  local status="unknown"
  for _ in $(seq 1 60); do
    status="$(docker inspect --format '{{if .State.Health}}{{.State.Health.Status}}{{else}}none{{end}}' "$GIFTKEEPER_CONTAINER_NAME" 2>/dev/null || echo missing)"
    if [ "$status" = "healthy" ]; then return 0; fi
    sleep 2
  done
  docker logs --tail 50 "$GIFTKEEPER_CONTAINER_NAME" >&2 || true
  die "container did not become healthy after ~120 s (last status: $status)"
}

# header_of <header-dump-file> <name> -> value (case-insensitive name, CR stripped)
header_of() {
  awk -v h="$(printf '%s' "$2" | tr '[:upper:]' '[:lower:]')" '
    { line=$0; sub(/\r$/, "", line); i=index(line, ":")
      if (i>0 && tolower(substr(line,1,i-1))==h) { v=substr(line,i+1); sub(/^ +/, "", v); print v; exit } }' "$1"
}

status_of() { head -n 1 "$1" | awk '{print $2}'; }

rand_password() { head -c 18 /dev/urandom | od -An -tx1 | tr -d ' \n'; }

step "build and start ($SMOKE_PROJECT on port $SMOKE_PORT)"
compose down -v --remove-orphans >/dev/null 2>&1 || true
compose up -d --build
wait_healthy
ok "container healthy"

step "health"
health="$(curl -fsS "$base/api/health")" || die "GET /api/health failed"
expect "GET /api/health reports ok" "ok" "$(jq -r .status <<<"$health")"

step "security headers and static serving"
curl -fsS -D "$tmp/h_root" -o "$tmp/root.html" "$base/" || die "GET / failed"
csp="$(header_of "$tmp/h_root" content-security-policy)"
expect_contains "CSP default-src" "$csp" "default-src 'self'"
expect_contains "CSP script-src" "$csp" "script-src 'self'"
expect_contains "CSP frame-ancestors" "$csp" "frame-ancestors 'none'"
expect "X-Content-Type-Options" "nosniff" "$(header_of "$tmp/h_root" x-content-type-options)"
expect "X-Frame-Options" "DENY" "$(header_of "$tmp/h_root" x-frame-options)"
expect "Referrer-Policy" "same-origin" "$(header_of "$tmp/h_root" referrer-policy)"
expect_contains "Permissions-Policy" "$(header_of "$tmp/h_root" permissions-policy)" "camera=()"
expect_contains "/ serves the SPA index.html" "$(tr '[:upper:]' '[:lower:]' <"$tmp/root.html")" "<html"
index_cache="$(header_of "$tmp/h_root" cache-control)"
case "$index_cache" in *no-cache* | *no-store*) ok "index.html is not cached (Cache-Control: $index_cache)" ;; *) fail "index.html Cache-Control is '$index_cache'" ;; esac

asset="$(grep -Eo '/assets/[^"'"'"' >]+' "$tmp/root.html" | head -n 1 || true)"
if [ -n "$asset" ]; then
  curl -fsS -D "$tmp/h_asset" -o /dev/null "$base$asset" || fail "GET $asset failed"
  expect_contains "$asset is immutable" "$(header_of "$tmp/h_asset" cache-control)" "immutable"
else
  fail "no /assets/ reference found in index.html"
fi

curl -fsS -o "$tmp/spa.html" "$base/some/deep/route" || fail "SPA fallback request failed"
if cmp -s "$tmp/root.html" "$tmp/spa.html"; then ok "SPA fallback returns index.html"; else fail "SPA fallback differs from index.html"; fi

curl -sS -D "$tmp/h_404" -o "$tmp/404.json" "$base/api/does-not-exist" || true
expect "unknown /api path -> 404" "404" "$(status_of "$tmp/h_404")"
if jq -e '.error' "$tmp/404.json" >/dev/null 2>&1; then ok "unknown /api path returns a JSON error"; else fail "unknown /api path body is not JSON"; fi

curl -sS -D "$tmp/h_api" -o /dev/null "$base/api/health"
expect "Cache-Control on /api" "no-store" "$(header_of "$tmp/h_api" cache-control)"

step "first-run setup"
expect "needs_setup on a fresh volume" "true" "$(curl -fsS "$base/api/setup" | jq -r .needs_setup)"
username="smoke-admin"
password="$(rand_password)"
setup_body="$(jq -n --arg u "$username" --arg p "$password" '{username:$u, display_name:"Smoke Admin", password:$p, locale:"cs"}')"
code="$(curl -sS -o "$tmp/setup.json" -w '%{http_code}' -H 'Content-Type: application/json' -d "$setup_body" "$base/api/setup")"
case "$code" in 200 | 201) ok "POST /api/setup -> $code" ;; *) die "POST /api/setup returned $code: $(cat "$tmp/setup.json")" ;; esac
expect "needs_setup afterwards" "false" "$(curl -fsS "$base/api/setup" | jq -r .needs_setup)"
code="$(curl -sS -o /dev/null -w '%{http_code}' -H 'Content-Type: application/json' -d "$setup_body" "$base/api/setup")"
expect "second setup is rejected" "409" "$code"

step "login and API access"
login_body="$(jq -n --arg u "$username" --arg p "$password" '{username:$u, password:$p}')"
code="$(curl -sS -o "$tmp/login.json" -w '%{http_code}' -c "$tmp/jar" -H 'Content-Type: application/json' -d "$login_body" "$base/api/auth/login")"
require "login" "200" "$code"
csrf="$(jq -r .csrf_token "$tmp/login.json")"
if [ -z "$csrf" ] || [ "$csrf" = "null" ]; then die "login response has no csrf_token"; fi
expect "unauthenticated request" "401" "$(curl -sS -o /dev/null -w '%{http_code}' "$base/api/people")"
code="$(curl -sS -o /dev/null -w '%{http_code}' -b "$tmp/jar" -H 'Content-Type: application/json' -d '{"name":"No CSRF"}' "$base/api/people")"
expect "write without CSRF header" "403" "$code"
code="$(curl -sS -o "$tmp/person.json" -w '%{http_code}' -b "$tmp/jar" -H "X-CSRF-Token: $csrf" -H 'Content-Type: application/json' -d '{"name":"Smoke Person"}' "$base/api/people")"
if [ "$code" != "201" ]; then die "create person returned $code: $(cat "$tmp/person.json")"; fi
ok "create person -> 201"
person_id="$(jq -r .id "$tmp/person.json")"
if [ -z "$person_id" ] || [ "$person_id" = "null" ]; then die "created person has no id"; fi

step "restart and persistence"
compose restart
wait_healthy
ok "container healthy again after restart"
code="$(curl -sS -o /dev/null -w '%{http_code}' -c "$tmp/jar2" -H 'Content-Type: application/json' -d "$login_body" "$base/api/auth/login")"
require "login after restart" "200" "$code"
code="$(curl -sS -o "$tmp/person2.json" -w '%{http_code}' -b "$tmp/jar2" "$base/api/people/$person_id")"
expect "person is readable after restart" "200" "$code"
expect "person name after restart" "Smoke Person" "$(jq -r .name "$tmp/person2.json" 2>/dev/null || true)"

step "runtime facts"
size_bytes="$(docker image inspect --format '{{.Size}}' "$GIFTKEEPER_IMAGE")"
echo "  image size: $((size_bytes / 1024 / 1024)) MiB ($size_bytes bytes)"
echo "  idle memory: $(docker stats --no-stream --format '{{.MemUsage}} ({{.MemPerc}})' "$GIFTKEEPER_CONTAINER_NAME")"
echo "  runs as: $(docker inspect --format '{{.Config.User}}' "$GIFTKEEPER_CONTAINER_NAME")  read-only rootfs: $(docker inspect --format '{{.HostConfig.ReadonlyRootfs}}' "$GIFTKEEPER_CONTAINER_NAME")"

echo
if [ "$failures" -eq 0 ]; then
  echo "SMOKE TEST PASSED"
else
  echo "SMOKE TEST FAILED ($failures check(s))" >&2
  exit 1
fi
