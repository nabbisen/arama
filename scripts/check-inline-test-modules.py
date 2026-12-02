#!/usr/bin/env python3
"""T092: the owner's rule ("Under `src/` directory, separate test modules
from implementation") is now a blanket one - every inline `#[test]` module
moves to its own `tests.rs` (or a named sibling, e.g. `presentation_tests.rs`),
regardless of size. This guard exists so that rule does not quietly erode
again: it fails if any `.rs` file under `app/src`, `crates/*/src`,
`crates/*/*/src`, or `env/src` - other than a `tests.rs` file or anything
under a `tests/` directory - declares a `mod ... { ... }` block whose body
contains a `#[test]` attribute.

Unlike scripts/check-untranslated-strings.sh's plain brace-count heuristic,
this does real Rust-aware tokenizing (string/char literals, raw strings,
line/block comments) before counting braces - a brace-count-only approach
miscounts on the `{}` placeholders inside this codebase's own `format!`/
`assert_eq!` strings, which this script's first draft actually hit.
"""
import re
import subprocess
import sys
from pathlib import Path


def iter_tokens_ignoring_literals(text: str):
    """Yield (index, char) for every '{' and '}' that is real code, not
    inside a string/char literal or a comment."""
    i = 0
    n = len(text)
    while i < n:
        c = text[i]
        if c == "/" and i + 1 < n and text[i + 1] == "/":
            j = text.find("\n", i)
            i = n if j == -1 else j
            continue
        if c == "/" and i + 1 < n and text[i + 1] == "*":
            depth_c = 1
            i += 2
            while i < n and depth_c > 0:
                if text[i:i + 2] == "/*":
                    depth_c += 1
                    i += 2
                elif text[i:i + 2] == "*/":
                    depth_c -= 1
                    i += 2
                else:
                    i += 1
            continue
        if c == "r" and i + 1 < n and (text[i + 1] == '"' or text[i + 1] == "#"):
            k = i + 1
            hashes = 0
            while k < n and text[k] == "#":
                hashes += 1
                k += 1
            if k < n and text[k] == '"':
                k += 1
                terminator = '"' + ("#" * hashes)
                end = text.find(terminator, k)
                i = n if end == -1 else end + len(terminator)
                continue
        if c == '"':
            k = i + 1
            while k < n:
                if text[k] == "\\":
                    k += 2
                    continue
                if text[k] == '"':
                    k += 1
                    break
                k += 1
            i = k
            continue
        if c == "'":
            m = re.match(r"'(\\u\{[0-9a-fA-F]+\}|\\.|[^'\\])'", text[i:i + 16])
            if m:
                i += m.end()
                continue
            i += 1
            continue
        if c in "{}":
            yield i, c
        i += 1


MOD_OPEN_RE = re.compile(r"(?m)^[ \t]*mod[ \t]+[A-Za-z_][A-Za-z0-9_]*[ \t]*\{[ \t]*$")
TEST_ATTR_RE = re.compile(r"#\[test\]")


def find_violations(path: Path) -> list[int]:
    text = path.read_text(encoding="utf-8")
    opens = {m.start(): m for m in MOD_OPEN_RE.finditer(text)}
    test_positions = [m.start() for m in TEST_ATTR_RE.finditer(text)]

    # Stack of (open_text_index, open_brace_index) for every currently-open
    # `mod ... {` block, keyed by the depth it opened at.
    stack = []  # list of dict(start=..., brace_idx=..., has_test=False)
    violations = []
    depth = 0

    def line_of(idx: int) -> int:
        return text.count("\n", 0, idx) + 1

    # Walk brace tokens; whenever we pass a known `mod ... {` opener's own
    # brace, push a frame. Track every real '{'/'}' with its text index so
    # mod-open detection and depth tracking share one pass.
    mod_open_by_brace_idx = {}
    for start, m in opens.items():
        brace_idx = text.index("{", start)
        mod_open_by_brace_idx[brace_idx] = start

    sorted_test_positions = sorted(test_positions)

    for idx, c in iter_tokens_ignoring_literals(text):
        if c == "{":
            depth += 1
            if idx in mod_open_by_brace_idx:
                stack.append({"start": mod_open_by_brace_idx[idx], "depth": depth, "has_test": False})
        else:  # '}'
            # Any #[test] whose position falls before this close and after
            # the last depth change is already accounted for below; instead
            # of tracking per-token, just mark frames lazily when popping.
            depth -= 1
            while stack and depth < stack[-1]["depth"]:
                frame = stack.pop()
                has_test = any(frame["start"] < p < idx for p in sorted_test_positions)
                if has_test:
                    violations.append(line_of(frame["start"]))

    return sorted(violations)


def main() -> int:
    repo_root = subprocess.check_output(
        ["git", "rev-parse", "--show-toplevel"], text=True
    ).strip()
    root = Path(repo_root)

    candidates: list[Path] = []
    for pattern in ("app/src", "env/src"):
        base = root / pattern
        if base.is_dir():
            candidates.extend(base.rglob("*.rs"))
    for pattern in ("crates/*/src", "crates/*/*/src"):
        for base in root.glob(pattern):
            candidates.extend(base.rglob("*.rs"))

    fail = False
    for path in sorted(set(candidates)):
        rel = path.relative_to(root)
        parts = rel.parts
        if path.name == "tests.rs" or "tests" in parts[:-1]:
            continue
        for line in find_violations(path):
            fail = True
            print(f"{rel}:{line}: inline test module (mod ... {{ ... }} containing #[test])")

    if fail:
        print(
            "\ninline-test-modules check failed: move the module(s) above into "
            "their own tests.rs (or named sibling) file, per the Testing "
            "Guidelines rule.",
            file=sys.stderr,
        )
        return 1

    print("inline-test-modules check passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
