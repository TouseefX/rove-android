#!/usr/bin/env python3
"""Expose the linker stderr that follows rustc's human-format error.

Short compiler diagnostics omit linker notes entirely. When a runner log is
unavailable, a bounded single annotation preserves the relevant context. Long
link command lines are shortened so they cannot crowd out the actual error.
"""
import re
import sys
from pathlib import Path

ANSI = re.compile(r"\x1b\[[0-9;]*[A-Za-z]")
LINK_ERROR = re.compile(r"^\s*error: linking with .+ failed")


def extract(text):
    lines = [ANSI.sub("", line).rstrip() for line in text.splitlines()]
    start = next((i for i, line in enumerate(lines) if LINK_ERROR.search(line)), None)
    if start is None:
        return None
    out = []
    for line in lines[start:start + 100]:
        if line.startswith("error: could not compile") or line.startswith("warning: build failed"):
            break
        if len(line) > 700:
            line = line[:250] + " ... [long line truncated] ... " + line[-250:]
        out.append(line)
    # The tail is more useful than build command arguments if the block is large.
    result = "\n".join(out)
    return result if len(result) <= 5000 else result[:1000] + "\n...\n" + result[-3900:]


def escape(text):
    return text.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")


def main(path):
    try:
        data = Path(path).read_text(errors="replace")
    except OSError:
        return
    detail = extract(data)
    if detail:
        print("::error title=linker diagnostic::" + escape(detail))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: linker_diagnostic.py LOG")
    main(sys.argv[1])
