#!/usr/bin/env python3
"""Turn `cargo --message-format=json` output into GitHub check annotations.

RustCord's own workflows only need to pass or fail. This fork's do not: the
sandbox it is developed in has no Rust toolchain and no crates.io access (only
github.com, codeload, api.github.com, npmjs and PyPI are reachable), so a build
here cannot be run locally and its log cannot be downloaded either -- Actions
serves logs from results-receiver.actions.githubusercontent.com, which is not
reachable. Annotations are served by api.github.com, which is, so this puts every
compiler error there instead.

Reads one or more files of cargo's JSON lines; writes workflow commands on stdout.
"""
import json
import sys

# GitHub's limits are per-check-run, and a wall of 400 derived errors tells you
# nothing. Distinct (file, line) first, and the crate's own code before its
# dependencies.
LIMIT = int(__import__("os").environ.get("REPORT_LIMIT", "45"))
OUR_CODE = ("apps/", "crates/discord/", "crates/rencord/", "crates/voice/")


def first_span(m):
    """Where a diagnostic points. cargo puts them in `spans`, and the primary one
    is the place worth printing; a whole-macro span is not."""
    spans = m.get("spans") or []
    for s in spans:
        if s.get("is_primary") and s.get("file_name"):
            return s
    for s in spans:
        if s.get("file_name"):
            return s
    return m.get("span") or {}


def esc(text: str) -> str:
    """Escaping a workflow command's payload, per GitHub's own rules."""
    return text.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")


def main(paths):
    errors, notes = [], 0
    for path in paths:
        try:
            raw = open(path, encoding="utf-8", errors="replace").read()
        except OSError as e:
            print(f"::warning::{esc(str(e))}")
            continue
        for line in raw.splitlines():
            line = line.strip()
            if not line.startswith("{"):
                continue
            try:
                msg = json.loads(line)
            except ValueError:
                continue
            if msg.get("reason") not in ("compiler-message", "diagnostic-rendered"):
                continue
            m = msg.get("message") or {}
            if m.get("reason") == "canceling because of errors":
                continue
            if m.get("level") == "error":
                # Some diagnostics (E0382's headline, for one) carry an empty
                # span and put the place in a child instead.
                if not (m.get("span") or {}).get("file_name"):
                    m["span"] = first_span(m)
                if not (m.get("span") or {}).get("file_name"):
                    for c in m.get("children") or []:
                        sp = c.get("span") or c.get("spans") or {}
                        if isinstance(sp, list):
                            sp = next((x for x in sp if x.get("file_name")), {})
                        if sp.get("file_name"):
                            m["span"] = sp
                            break
                errors.append(m)
            elif m.get("level") == "warning" and "unexpected" in (m.get("message") or ""):
                notes += 1

    def rank(m):
        span = m.get("span") or {}
        f = span.get("file_name") or ""
        return (0 if f.startswith(OUR_CODE) else 1, f, int(span.get("line_start") or 0))

    errors.sort(key=rank)
    seen, shown = set(), 0
    for m in errors:
        if shown >= LIMIT:
            break
        span = m.get("span") or {}
        f = (span.get("file_name") or "").replace("/home/runner/work/luai/luai/", "").replace("\\", "/")
        ln = int(span.get("line_start") or 0)
        col = int(span.get("column_start") or 0)
        code = (m.get("code") or {}).get("code") or ""
        text = " ".join((m.get("message") or "").split())
        # A span can cover a whole macro body; the first line is the useful one.
        text = text.split(" | ")[0]
        # A failed link has no file to point at, and rustc puts the linker's own words
        # in the diagnostic's children -- which is the only part that says *why*. The
        # clang command line is one of those children too, and it is thousands of
        # characters of no interest, so the interesting ones are picked by content.
        if not f:
            kids = [" ".join((c.get("message") or "").split()) for c in (m.get("children") or [])]
            picks = [k for k in kids if any(w in k for w in ("ld.lld", "rust-lld", "undefined", "cannot find", "No such file", "ld: "))]
            if not picks:
                picks = [k[:300] for k in kids if k][:3]
            for k in picks[:6]:
                print(f"::error::{esc(k)[:700]}")
        key = (f, ln, code, text[:100])
        if key in seen:
            continue
        seen.add(key)
        label = f"[{code}] " if code else ""
        # The location goes in the body as well as in the fields: GitHub maps an
        # annotation's path against the diff, and a file that isn't in it lands
        # the annotation on the workflow instead.
        print(f"::error file={f},line={ln},col={col}::{esc(f'{f}:{ln}:{col}: {label}{text}')[:500]}")
        shown += 1

    left = len(errors) - shown
    if left > 0:
        print(f"::notice::{esc(f'{shown} of {len(errors)} error messages shown (REPORT_LIMIT={LIMIT}); the rest repeat these files')}")
    print(f"::notice::{esc(f'{len(errors)} error messages, {notes} odd warnings, {shown} reported')}")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
