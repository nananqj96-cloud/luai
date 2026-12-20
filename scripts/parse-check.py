#!/usr/bin/env python3
"""Parse Rust files with tree-sitter and report syntax errors.

This is not a type check -- nothing here can do that without the Rust toolchain,
which this sandbox cannot install (no crates.io, no static.rust-lang.org). It
catches the mistakes a blind edit makes: unbalanced braces, a stray comma, a
mismatched bracket, a statement where an expression belongs.
"""
import sys
import tree_sitter_rust
from tree_sitter import Language, Parser

LANG = Language(tree_sitter_rust.language())
parser = Parser(LANG)

bad = 0
for path in sys.argv[1:]:
    try:
        src = open(path, "rb").read()
    except OSError as e:
        print(f"{path}: unreadable: {e}")
        continue
    tree = parser.parse(src)
    errs = []

    def walk(n):
        if n.type == "ERROR" or n.is_missing:
            errs.append((n.start_point.row + 1, n.start_point.column + 1, src[n.start_byte:min(n.end_byte, n.start_byte + 60)].decode("utf8", "replace").replace("\n", "\\n")))
        for c in n.children:
            walk(c)

    walk(tree.root_node)
    if errs:
        bad += 1
        print(f"FAIL {path}")
        for row, col, snippet in errs[:12]:
            print(f"   line {row}, col {col}: {snippet!r}")
        if len(errs) > 12:
            print(f"   ...and {len(errs)-12} more")
    else:
        print(f"ok   {path}")
print(f"\n{len(sys.argv)-1-bad}/{len(sys.argv)-1} files parse cleanly")
sys.exit(1 if bad else 0)
