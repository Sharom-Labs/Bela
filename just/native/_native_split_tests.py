"""Move unit tests that need the whole operation table into the facade.

Part of ``just/native/split_native.py``. After the split the base crate's own test
binary cannot link the operation crates (they depend on the non-test copy of
the base), and an operation crate's test binary would link a second copy of
itself through the facade. So test modules that may need the whole table run
in the facade's test binary instead:

- every ``#[cfg(test)] mod`` (inline or file) in an operation crate, and in
  the base crate's ``src/ops``;
- the base crate's separate test files outside ``ops`` (``#[cfg(test)] mod
  x;``: ``tests.rs``, ``object/tests_*.rs``, ``arrays/tests.rs``, ...).
  Inline test modules of the base model stay in the base crate.

A moved test module keeps its module path: the facade gets a test-only mirror
of each parent module (``crates/bela-native/src/unit_tests/<path>/mod.rs``)
that glob-re-exports the original module and repeats its private ``use``
lines, so ``super::*``, ``super::super::x`` and ``crate::...`` resolve as
before. File modules are moved with ``git mv`` (history follows); inline
modules are cut out into files of their own.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import re
import subprocess
from dataclasses import dataclass, field

IDENT = r"[A-Za-z_][A-Za-z0-9_]*"
MOD_LINE = re.compile(rf"^(pub(?:\([^)]*\))?\s+)?mod\s+({IDENT})\s*(;|\{{)")
INCLUDE_RE = re.compile(r'include_(?:str|bytes)!\(\s*"([^"]+)"\s*\)')
USE_START = re.compile(r"^(?:#\[cfg\(test\)\]\s*)?use\s")


def matching_brace(text: str, i: int) -> int:
    """Index of the `}` closing the `{` at `i` (skips strings, chars, comments)."""
    depth, n = 0, len(text)
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            i = text.find("\n", i)
            i = n if i < 0 else i
            continue
        if text.startswith("/*", i):
            j, d = i + 2, 1
            while j < n and d:
                if text.startswith("/*", j):
                    d, j = d + 1, j + 2
                elif text.startswith("*/", j):
                    d, j = d - 1, j + 2
                else:
                    j += 1
            i = j
            continue
        m = (
            re.compile(r'(?<![A-Za-z0-9_])b?r(#*)"').match(text, i)
            if c in "br"
            else None
        )
        if m and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")):
            end = text.find('"' + m.group(1), m.end())
            i = n if end < 0 else end + 1 + len(m.group(1))
            continue
        if c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            i = j + 1
            continue
        if c == "'":
            m = re.compile(
                r"'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]+\}|.)|[^\\'])'"
            ).match(text, i)
            if m:
                i = m.end()
                continue
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    raise ValueError("unbalanced braces")


@dataclass
class TestMod:
    file: Path  # declaring file
    parent: tuple[str, ...]  # module path of the declaring module
    name: str
    inline: bool
    start: int  # char range of the declaration (attributes included)
    end: int
    attrs: list[str] = field(default_factory=list)  # other attributes, docs
    body: str = ""  # inline modules


def find_test_mods(
    text: str, file: Path, parent: tuple[str, ...], inline_ok: bool
) -> list[TestMod]:
    lines = text.splitlines(keepends=True)
    offsets, pos = [], 0
    for line in lines:
        offsets.append(pos)
        pos += len(line)
    found: list[TestMod] = []
    skip_until = -1
    for k, line in enumerate(lines):
        if offsets[k] < skip_until:
            continue
        m = MOD_LINE.match(line)
        if not m:
            continue
        j, attrs, is_test = k - 1, [], False
        while j >= 0 and (lines[j].startswith("#[") or lines[j].startswith("///")):
            if lines[j].strip() == "#[cfg(test)]":
                is_test = True
            else:
                attrs.insert(0, lines[j].rstrip("\n"))
            j -= 1
        if not is_test:
            continue
        start = offsets[j + 1]
        if m.group(3) == ";":
            end = offsets[k] + len(line)
            found.append(TestMod(file, parent, m.group(2), False, start, end, attrs))
        elif inline_ok:
            brace = offsets[k] + line.index("{", m.end(2))
            close = matching_brace(text, brace)
            end = close + 1
            if end < len(text) and text[end] == "\n":
                end += 1
            body = text[brace + 1 : close].strip("\n") + "\n"
            found.append(
                TestMod(file, parent, m.group(2), True, start, end, attrs, body)
            )
            skip_until = end
    return found


ITEM_RE = re.compile(
    r"^(?P<ind>(?:    )?)(?P<item>(?:const |unsafe |async |extern \"C\" )*fn |struct |enum |const |static |type |trait |union )",
    re.MULTILINE,
)


def publicize_items(text: str) -> str:
    """Private top-level items, and private methods of inherent impls, become
    `pub`: the module's tests now live in another crate."""
    inherent = []  # char ranges of inherent impl bodies
    for m in re.finditer(r"^impl\b[^{;]*\{", text, re.MULTILINE):
        head = m.group(0)
        if re.search(r"\bfor\b", head):
            continue
        try:
            inherent.append((m.end(), matching_brace(text, m.end() - 1)))
        except ValueError:
            pass

    def sub(m: re.Match) -> str:
        if m.group("ind"):
            if not any(a <= m.start() < b for a, b in inherent):
                return m.group(0)
            if m.group("item").split()[-1] != "fn":
                return m.group(0)
        return m.group("ind") + "pub " + m.group("item")

    text = ITEM_RE.sub(sub, text)
    out, k = [], 0
    for m in re.finditer(r"^(?:pub )?struct\b[^;{(]*\{", text, re.MULTILINE):
        try:
            close = matching_brace(text, m.end() - 1)
        except ValueError:
            continue
        body = re.sub(
            rf"^    (?!pub\b)({IDENT}\s*:)",
            r"    pub \1",
            text[m.end() : close],
            flags=re.MULTILINE,
        )
        out.append(text[k : m.end()] + body)
        k = close
    out.append(text[k:])
    return "".join(out)


def crate_macros(text: str) -> str:
    """`macro_rules!` the module re-exports `pub(crate)`: copied into the
    mirror (they cannot be exported to another crate)."""
    out = ""
    for m in re.finditer(rf"^pub\(crate\) use ({IDENT});", text, re.MULTILINE):
        name = m.group(1)
        d = re.search(rf"^macro_rules!\s*{name}\s*\{{", text, re.MULTILINE)
        if not d:
            continue
        end = matching_brace(text, d.end() - 1) + 1
        out += "#[allow(unused_macros)]\n" + text[d.start() : end] + "\n"
        out += f"#[allow(unused_imports)]\npub(crate) use {name};\n"
    return out


def private_uses(text: str) -> list[str]:
    """Top-level non-`pub` `use` statements (the parent's names for `super::*`)."""
    out, lines, k = [], text.splitlines(), 0
    while k < len(lines):
        line = lines[k]
        if USE_START.match(line) or (
            line == "#[cfg(test)]"
            and k + 1 < len(lines)
            and lines[k + 1].startswith("use ")
        ):
            stmt = [line]
            while not stmt[-1].rstrip().endswith(";") and k + 1 < len(lines):
                k += 1
                stmt.append(lines[k])
            out.append("\n".join(stmt))
        k += 1
    return out


def child_files(src: Path, file: Path, name: str) -> list[Path]:
    """The file (and subdirectory) of `mod name;` declared in `file`."""
    if file.name in ("mod.rs", "lib.rs"):
        base = file.parent
    else:
        base = file.parent / file.stem
    out = [p for p in (base / f"{name}.rs", base / name) if p.exists()]
    if not out:
        raise SystemExit(f"cannot find module {name} declared in {file}")
    return out


def path_modules(src: Path) -> dict[Path, tuple[str, ...]]:
    """Files loaded with `#[path = "x.rs"] mod name;` -> their module path."""
    out = {}
    for f in sorted(src.rglob("*.rs")):
        text = f.read_text(encoding="utf-8")
        for m in re.finditer(
            rf'#\[path\s*=\s*"([^"]+)"\]\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+({IDENT})\s*;',
            text,
        ):
            target = (f.parent / m.group(1)).resolve()
            out[target] = (f, m.group(2))
    return out


def module_of(src: Path, file: Path, paths: dict) -> tuple[str, ...]:
    if file.resolve() in paths:
        decl, name = paths[file.resolve()]
        return module_of(src, decl, paths) + (name,)
    parts = list(file.relative_to(src).with_suffix("").parts)
    if parts[-1] in ("mod", "lib"):
        parts.pop()
    return tuple(parts)


@dataclass
class Plan:
    mods: list[TestMod]
    crate_of: dict[tuple[str, ...], str]  # parent module -> crate ident
    uses: dict[tuple[str, ...], list[str]]
    unit_tests: list[tuple[str, str]]  # whole test units: (crate, unit)
    files_of: dict[tuple[str, ...], Path] = field(default_factory=dict)


def collect(
    crates_dir: Path, base: str, areas: list[str], test_units: dict[str, str]
) -> Plan:
    mods, crate_of, uses, files_of = [], {}, {}, {}
    for crate in [base, *areas]:
        src = crates_dir / crate / "src"
        paths = path_modules(src)
        ident = crate.replace("-", "_")
        for f in sorted(src.rglob("*.rs")):
            parent = module_of(src, f, paths)
            files_of.setdefault(parent, f)
            if parent[:1] == ("ops",) and len(parent) >= 2 and parent[1] in test_units:
                continue  # inside a whole test unit: moves with it
            in_ops = parent[:1] == ("ops",)
            inline_ok = crate != base or in_ops
            text = f.read_text(encoding="utf-8")
            found = find_test_mods(text, f, parent, inline_ok)
            if found:
                mods += found
                uses[parent] = private_uses(text)
                for k in range(1, len(parent) + 1):
                    crate_of.setdefault(parent[:k], ident)
    # Inside a test file that moves as a whole, nested test modules move with it.
    moving = []
    for t in mods:
        if not t.inline:
            src = next(
                s
                for s in (crates_dir / c / "src" for c in [base, *areas])
                if s in t.file.parents
            )
            moving += child_files(src, t.file, t.name)

    def inside(f: Path) -> bool:
        return any(f == m or m in f.parents or f == m.with_suffix("") for m in moving)

    mods = [t for t in mods if not inside(t.file)]
    uses = {k: v for k, v in uses.items() if any(t.parent == k for t in mods)}
    units = sorted(test_units.items())
    return Plan(mods, crate_of, uses, [(c, u) for u, c in units], files_of)


def git(root: Path, *args: str) -> None:
    subprocess.run(["git", *args], cwd=root, check=True, capture_output=True)


MIRROR_HEAD = """\
//! Test-only mirror of `{path}` (generated by just/native/split_native.py): the
//! module's tests run in the facade, where the whole operation table links.
#![allow(unused_imports)]

pub use {crate}::{path}::*;
"""


def apply(root: Path, base: str, areas: list[str], test_units: dict[str, str]) -> dict:
    """Move the tests; returns declarations for the facade's lib.rs/ops/mod.rs."""
    crates_dir = root / "crates"
    facade_src = crates_dir / "bela-native" / "src"
    dest = facade_src / "unit_tests"
    plan = collect(crates_dir, base, areas, test_units)
    tree: dict[tuple[str, ...], dict] = {}

    def node(path):
        for k in range(1, len(path) + 1):
            tree.setdefault(path[:k], {"children": set(), "tests": []})
            if k > 1:
                tree[path[: k - 1]]["children"].add(path[k - 1])
        return (
            tree.setdefault(path, {"children": set(), "tests": []})
            if path
            else root_node
        )

    root_node = {"children": set(), "tests": []}
    # Cut declarations out of their files (from the end, offsets stay valid).
    by_file: dict[Path, list[TestMod]] = {}
    for t in plan.mods:
        by_file.setdefault(t.file, []).append(t)
    for f, ts in by_file.items():
        text = f.read_text(encoding="utf-8")
        for t in sorted(ts, key=lambda t: -t.start):
            text = text[: t.start] + text[t.end :]
            s = t.start
            while text[max(0, s - 2) : s] == "\n\n" and text[s : s + 1] == "\n":
                text = text[:s] + text[s + 1 :]
        text = publicize_items(text.rstrip("\n") + "\n")
        f.write_text(text, encoding="utf-8")
    moved = 0
    moves: list[tuple[Path, Path]] = []
    for t in plan.mods:
        target_dir = dest.joinpath(*t.parent)
        target_dir.mkdir(parents=True, exist_ok=True)
        if t.inline:
            out = target_dir / f"{t.name}.rs"
            if out.exists():
                raise SystemExit(f"duplicate test module {out}")
            out.write_text(t.body, encoding="utf-8")
            git(root, "add", str(out))
            sources = [(t.file.parent, t.body)]
        else:
            src = next(
                c for c in [base, *areas] if (crates_dir / c / "src") in t.file.parents
            )
            sources = []
            for p in child_files(crates_dir / src / "src", t.file, t.name):
                files = [p] if p.is_file() else sorted(p.rglob("*.rs"))
                sources += [(f.parent, f.read_text(encoding="utf-8")) for f in files]
                git(root, "mv", str(p), str(target_dir / p.name))
                moves.append((p, target_dir / p.name))
        # Data the test includes (`include_str!("x.golden")`) travels with it.
        for directory, text in sources:
            for m in INCLUDE_RE.finditer(text):
                data = directory / m.group(1)
                if data.is_file() and target_dir not in data.parents:
                    rel = data.relative_to(directory)
                    (target_dir / rel).parent.mkdir(parents=True, exist_ok=True)
                    git(root, "mv", str(data), str(target_dir / rel))
                    moves.append((data, target_dir / rel))
        moved += 1
        top = root_node if not t.parent else node(t.parent)
        if t.parent and t.parent[0] == "ops" and len(t.parent) == 1:
            top = node(("ops",))
        top["tests"].append(t)
    for crate, unit in plan.unit_tests:
        ops = crates_dir / crate / "src" / "ops"
        (dest / "ops").mkdir(parents=True, exist_ok=True)
        for p in [ops / f"{unit}.rs", ops / unit]:
            if p.exists():
                git(root, "mv", str(p), str(dest / "ops" / p.name))
                moves.append((p, dest / "ops" / p.name))
        node(("ops",))["tests"].append(TestMod(Path(), ("ops",), unit, False, 0, 0, []))
        moved += 1

    # Mirror modules.
    def decl(t: TestMod, rel: str | None) -> str:
        attrs = "".join(a + "\n" for a in t.attrs)
        path = f'#[path = "{rel}"]\n' if rel else ""
        return f"{attrs}{path}mod {t.name};\n"

    for path, info in sorted(tree.items()):
        if path == ("ops",):
            continue
        text = MIRROR_HEAD.format(
            path="::".join(path), crate=plan.crate_of.get(path, base.replace("-", "_"))
        )
        source = plan.files_of.get(path)
        if source is not None and source.exists():
            original = source.read_text(encoding="utf-8")
            opened = publicize_items(original)
            if opened != original:
                source.write_text(opened, encoding="utf-8")
            for u in private_uses(opened):
                text += u + "\n"
            text += crate_macros(opened)
        text += "\n"
        for c in sorted(info["children"]):
            text += f"pub mod {c};\n"
        for t in info["tests"]:
            text += decl(t, None)
        f = dest.joinpath(*path) / "mod.rs"
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(text, encoding="utf-8")
        git(root, "add", str(f))

    lib_decls = ""
    for c in sorted(c for (c,) in [p for p in tree if len(p) == 1] if c != "ops"):
        lib_decls += f'#[cfg(test)]\n#[path = "unit_tests/{c}/mod.rs"]\npub mod {c};\n'
    for t in root_node["tests"]:
        lib_decls += "#[cfg(test)]\n" + decl(t, f"unit_tests/{t.name}.rs")
    ops_decls = ""
    if ("ops",) in tree:
        info = tree[("ops",)]
        for c in sorted(info["children"]):
            ops_decls += f'#[cfg(test)]\n#[path = "../unit_tests/ops/{c}/mod.rs"]\npub mod {c};\n'
        for t in info["tests"]:
            ops_decls += "#[cfg(test)]\n" + decl(t, f"../unit_tests/ops/{t.name}.rs")
    return {
        "lib": lib_decls,
        "ops": ops_decls,
        "moved": moved,
        "dir": dest,
        "moves": moves,
    }
