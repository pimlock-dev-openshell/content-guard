#!/usr/bin/env bash
# SPDX-FileCopyrightText: Copyright (c) 2025-2026 NVIDIA CORPORATION & AFFILIATES. All rights reserved.
# SPDX-License-Identifier: Apache-2.0

# Content guard checks, run by the shared compat action against a released
# gateway with the content guard registered. The action documents the
# environment.

set -euo pipefail

UPSTREAM_PORT="$(python3 -I -c 'import socket; s = socket.socket(); s.bind(("0.0.0.0", 0)); print(s.getsockname()[1])')"
SANDBOX="cg-$RUN_ID"
CLI=("$OPENSHELL_CLI" --gateway-endpoint "$GATEWAY_ENDPOINT")
UPSTREAM_PID=""
SANDBOX_CREATED=0

cleanup() {
  if [[ "$SANDBOX_CREATED" -eq 1 ]]; then
    "${CLI[@]}" sandbox delete "$SANDBOX" >>"$LOG_DIR/checks.log" 2>&1 || true
  fi
  if [[ -n "$UPSTREAM_PID" ]]; then
    kill "$UPSTREAM_PID" 2>/dev/null || true
  fi
}
trap cleanup EXIT

fail() {
  printf 'FAIL %s\n' "$1" >&2
  exit 1
}

pass() {
  printf 'PASS %s\n' "$1"
}

create_sandbox() {
  local policy="$1"
  SANDBOX_CREATED=1
  if ! "${CLI[@]}" sandbox create --name "$SANDBOX" --policy "$policy" --from "$SANDBOX_IMAGE" \
    --no-tty --detach -- sleep infinity >>"$LOG_DIR/checks.log" 2>&1; then
    fail "sandbox $SANDBOX starts with policy $(basename "$policy")"
  fi
}

delete_sandbox() {
  "${CLI[@]}" sandbox delete "$SANDBOX" >>"$LOG_DIR/checks.log" 2>&1
  SANDBOX_CREATED=0
}

in_sandbox() {
  "${CLI[@]}" sandbox exec --name "$SANDBOX" --no-tty -- "$@"
}

get() {
  in_sandbox curl -sS -i --max-time 20 "http://host.openshell.internal:$UPSTREAM_PORT/$1"
}

python3 -I "$EXTENSION_DIR/test/upstream.py" "$UPSTREAM_PORT" >"$LOG_DIR/upstream.log" 2>&1 &
UPSTREAM_PID=$!
for _ in {1..30}; do
  kill -0 "$UPSTREAM_PID" 2>/dev/null || fail "test upstream starts"
  curl -fsS --max-time 1 "http://127.0.0.1:$UPSTREAM_PORT/clean" >/dev/null 2>&1 && break
  sleep 1
done

sed "s|\${UPSTREAM_PORT}|$UPSTREAM_PORT|g" "$EXTENSION_DIR/test/policy.yaml" >"$WORK_DIR/redact.yaml"
sed '/replacement:/d; s/mode: redact/mode: deny/' "$WORK_DIR/redact.yaml" >"$WORK_DIR/deny.yaml"

# Redact mode.
create_sandbox "$WORK_DIR/redact.yaml"

out="$(get clean 2>>"$LOG_DIR/checks.log")" || fail "clean response is delivered"
grep -Fq 'ordinary public text' <<<"$out" || fail "clean response passes unchanged: $out"
pass "clean response passes unchanged"

out="$(get sensitive 2>>"$LOG_DIR/checks.log")" || fail "sensitive response is delivered"
if ! grep -Fq 'contains [FILTERED] and [FILTERED]' <<<"$out" || grep -Fq 'prototype-secret' <<<"$out"; then
  fail "response terms are redacted: $out"
fi
pass "response terms are redacted"

out="$(in_sandbox curl -sS --max-time 20 "http://host.openshell.internal:$UPSTREAM_PORT/inspect" \
  --header 'content-type: application/json' \
  --data '{"note":"prototype-secret"}' 2>>"$LOG_DIR/checks.log")" || fail "request is delivered"
grep -Fq 'upstream saw no term' <<<"$out" || fail "request terms are redacted before the upstream: $out"
pass "request terms are redacted before the upstream"

delete_sandbox

# Deny mode, derived from the same policy.
create_sandbox "$WORK_DIR/deny.yaml"

out="$(get sensitive 2>>"$LOG_DIR/checks.log")" || fail "denied response returns an error response"
if ! grep -Fq 'HTTP/1.1 403 Forbidden' <<<"$out" || ! grep -Fq 'content_match' <<<"$out" ||
  grep -Fq 'prototype-secret' <<<"$out"; then
  fail "response with a term is denied: $out"
fi
pass "response with a term is denied"

out="$(get clean 2>>"$LOG_DIR/checks.log")" || fail "clean response is delivered in deny mode"
grep -Fq 'ordinary public text' <<<"$out" || fail "deny mode passes clean responses: $out"
pass "deny mode passes clean responses"

delete_sandbox
