#!/usr/bin/env bash
# Runs a `cargo test` command for the native smoke workflow and checks
# what it actually ran.
#
#   run-tests.sh LOG EXPECT -- cargo test ...
#
# LOG     file the command's stdout and stderr are written to, then printed.
# EXPECT  the exact number of tests that must pass in total, or "any".
#
# Why a file, not `| tee`: on 2026-12-03 a process left running after the
# tests held tee's pipe open, and the Windows job hung for six hours until
# GitHub cancelled it. A leftover process cannot hold a step open through
# a file.
#
# Why EXPECT: `--exact <name>` that matches no test runs zero tests and
# exits 0. After T092 moved these tests into submodules, every smoke step
# ran nothing and Windows reported success. Naming how many tests must
# pass makes a stale name fail the step instead.
set -euo pipefail

if [ "$#" -lt 4 ] || [ "$3" != "--" ]; then
  echo "usage: run-tests.sh LOG EXPECT -- command..." >&2
  exit 2
fi
log=$1
expect=$2
shift 3

status=0
"$@" >"$log" 2>&1 || status=$?
cat "$log"

if [ "$status" -ne 0 ]; then
  echo "::error::the test command exited with status $status"
  exit "$status"
fi

if [ "$expect" != "any" ]; then
  passed=$(awk '/^test result:/ { for (i = 2; i <= NF; i++) if ($i == "passed;") n += $(i - 1) } END { print n + 0 }' "$log")
  if [ "$passed" -ne "$expect" ]; then
    echo "::error::expected exactly $expect test(s) to pass, but $passed did. A test name in this workflow probably no longer matches a test."
    exit 1
  fi
  echo "confirmed: exactly $expect test(s) ran and passed"
fi
