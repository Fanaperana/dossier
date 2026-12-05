#!/usr/bin/env bash
# Run every Kani proof of crates/pure, one at a time with a time limit, and summarize.
# Usage (Linux or WSL): bash formal/run-kani.sh
set -u
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/kani-target}"
LIMIT="${KANI_LIMIT:-1500}"
# Cap memory (KB) so a hard proof cannot starve the machine; raise with KANI_MEM.
ulimit -v "${KANI_MEM:-8000000}"
ALL=$(for f in crates/pure/src/*.rs; do m=$(basename "$f" .rs); grep -A5 "#\[kani::proof\]" "$f" | grep -oE "fn [a-z0-9_]+" | sed "s/fn /$m::proofs::/"; done)
if [ $# -gt 0 ]; then HARNESSES="$*"; else HARNESSES="$ALL"; : > formal/kani-results.txt; fi
for h in $HARNESSES; do
  start=$(date +%s)
  out=$(timeout "$LIMIT" cargo kani -p dossier-pure --harness "$h" --exact 2>&1)
  code=$?
  secs=$(( $(date +%s) - start ))
  verdict=$(echo "$out" | grep -oE "VERIFICATION:- (SUCCESSFUL|FAILED)" | tail -1)
  covers=$(echo "$out" | grep -oE "[0-9]+ of [0-9]+ cover properties satisfied" | tail -1)
  checks=$(echo "$out" | grep -oE "SUMMARY:\s*\*\* [0-9]+ of [0-9]+ failed" | tail -1)
  [ $code -eq 124 ] && verdict="TIMEOUT after ${LIMIT}s"
  echo "$h | ${verdict:-ERROR (exit $code)} | ${checks} | ${covers} | ${secs}s" | tee -a formal/kani-results.txt
  if [ -z "$verdict" ] || [[ "$verdict" == *FAILED* ]]; then echo "$out" | tail -60 > "formal/kani-${h//::/__}.log"; fi
done
