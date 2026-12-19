# /// script
# requires-python = ">=3.11"
# ///
"""Link native type names in the API reference to their pages.

A type name such as `Matrix`, shown as a type, becomes [`Matrix`](...): in
the Type, Signature and Returns columns of tables, after ` : ` on the
heading line of a parameter, in the first paragraph of a Returns section,
and at the start of each Raises entry. Each part of a compound type is
linked (`dict[Symbol, MathSet]`); Python builtins stay plain. In a
signature cell, `x.m() -> T` becomes `x.m()` → [`T`](...). Fenced code,
including the Signature block, is left alone.

The type map comes from the reference pages themselves: class, result
type, and exception pages, and constructor pages titled with a
capitalised name (such as `Symbol`). A page never links to itself.

With --check, list the type names that are not linked yet and exit 1.
"""

import argparse
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REFERENCE = ROOT / "docs/site/pages/reference"
TYPE_ICONS = ("lucide/box", "lucide/package-check", "lucide/triangle-alert")
TYPE_COLUMNS = {"Type", "Signature", "Returns", "Return type"}
SPAN = re.compile(r"(?<!\[)`([^`\n]+)`(?!\]\()")
ANY_SPAN = re.compile(r"`[^`\n]+`")
LINK_END = re.compile(r"\]\([^)\s]*\)$")
NAME = re.compile(r"\b([A-Z][A-Za-z0-9_]*)\b")
TYPE_SHAPED = re.compile(r"^[A-Za-z_][\w\s\[\],|\\]*$")


def type_map():
    """Map each native type name to the page that documents it."""
    types = {}
    for path in sorted(REFERENCE.rglob("*.md")):
        text = path.read_text(encoding="utf-8")
        icon = re.match(r"---\nicon: (\S+)\n---\n", text)
        title = re.search(r"^# `([A-Za-z_][A-Za-z0-9_]*)`\s*$", text, re.M)
        if not icon or not title:
            continue
        name = title.group(1)
        if icon.group(1) in TYPE_ICONS or (
            icon.group(1) == "lucide/hammer" and name[0].isupper()
        ):
            types.setdefault(name, path)
    return types


class Linker:
    def __init__(self, types, page):
        self.types = types
        self.page = page
        self.found = []

    def href(self, name):
        target = self.types.get(name)
        if target is None or target == self.page:
            return None
        return Path(os.path.relpath(target, self.page.parent)).as_posix()

    def link_type(self, content, in_table):
        """The linked form of a type span's content, or None to keep it."""
        if not TYPE_SHAPED.match(content.replace("...", "")):
            return None
        out, buf, linked = [], "", False
        for i, part in enumerate(NAME.split(content)):
            href = self.href(part) if i % 2 else None
            if href is None:
                buf += part
                continue
            if buf:
                out.append(f"`{buf}`")
                buf = ""
            out.append(f"[`{part}`]({href})")
            self.found.append(part)
            linked = True
        if buf:
            out.append(f"`{buf}`")
        if not linked:
            return None
        text = "".join(out)
        if in_table:
            text = re.sub(r"(?<!\\)\|", r"\\|", text)
        return text

    def spans(self, text, in_table, signature=False, first_only=False):
        """Rewrite the type spans in `text`."""
        done = False

        def repl(mo):
            nonlocal done
            if done:
                return mo.group(0)
            done = first_only
            content = mo.group(1)
            if signature and " -> " in content:
                call, _, ret = content.rpartition(" -> ")
                linked = self.link_type(ret.strip(), in_table)
                return f"`{call}` → {linked or f'`{ret.strip()}`'}"
            return self.link_type(content, in_table) or mo.group(0)

        return SPAN.sub(repl, text)


def tidy(line):
    """Move edge spaces out of a code span that touches a link.

    Markdown strips them inside the span, so `dict[`[`A`](...)`, `[`B`](...)
    would render without the space after the comma.
    """
    out, last = [], 0
    for mo in ANY_SPAN.finditer(line):
        content = mo.group(0)[1:-1]
        before, after = line[: mo.start()], line[mo.end() :]
        touches = LINK_END.search(before) or after.startswith("[`")
        if touches and content.strip() and content != content.strip():
            core = content.strip()
            lead = content[: len(content) - len(content.lstrip())]
            trail = content[len(content.rstrip()) :]
            out.append(line[last : mo.start()] + f"{lead}`{core}`{trail}")
            last = mo.end()
    return "".join(out) + line[last:] if out else line


def split_cells(row):
    return re.split(r"(?<!\\)\|", row)


def rewrite(text, linker):
    lines = text.split("\n")
    fence = None
    section = None
    columns = None
    returns_open = False
    fenced = set()
    for i, line in enumerate(lines):
        stripped = line.lstrip()
        marker = re.match(r"(```+|~~~+)", stripped)
        if fence:
            fenced.add(i)
            if marker and stripped.startswith(fence):
                fence = None
            continue
        if marker:
            fenced.add(i)
            fence = marker.group(1)
            continue
        if line.startswith("## "):
            section = line[3:].strip()
            returns_open = section == "Returns"
            columns = None
            continue
        if line.startswith("|"):
            cells = split_cells(line)
            if columns is None:
                columns = {
                    j for j, c in enumerate(cells) if c.strip() in TYPE_COLUMNS
                }
                continue
            if re.fullmatch(r"\|[\s:|-]+\|?", line):
                continue
            for j in columns:
                if j < len(cells):
                    cells[j] = linker.spans(cells[j], True, signature=True)
            lines[i] = "|".join(cells)
            continue
        columns = None
        if section == "Parameters" and re.match(r"`[^`]+` : ", line):
            name, sep, rest = line.partition(" : ")
            lines[i] = name + sep + linker.spans(rest, False)
        elif section == "Returns" and returns_open:
            # Only the first paragraph, which names the type.
            if not line.strip():
                returns_open = not lines[i - 1].strip() or lines[i - 1].startswith("## ")
                continue
            lines[i] = linker.spans(line, False)
        elif section == "Raises" and re.match(r"(- )?`", line):
            lines[i] = linker.spans(line, False, first_only=True)
    return "\n".join(
        line if i in fenced else tidy(line) for i, line in enumerate(lines)
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="report, don't write")
    args = parser.parse_args()
    types = type_map()
    problems = 0
    for path in sorted(REFERENCE.rglob("*.md")):
        text = path.read_text(encoding="utf-8")
        linker = Linker(types, path)
        new = rewrite(text, linker)
        if new == text:
            continue
        rel = path.relative_to(ROOT).as_posix()
        if args.check:
            old_lines, new_lines = text.split("\n"), new.split("\n")
            for n, (a, b) in enumerate(zip(old_lines, new_lines), 1):
                if a != b:
                    problems += 1
                    print(f"{rel}:{n}: unlinked type or signature: {a.strip()[:100]}")
        else:
            path.write_text(new, encoding="utf-8")
            print(f"{rel}: linked {', '.join(sorted(set(linker.found))) or 'signatures'}")
    if args.check:
        if problems:
            print(f"{problems} line(s) to fix; run `just docs-link-types`")
            sys.exit(1)
        print("API reference type names are linked")


if __name__ == "__main__":
    main()
