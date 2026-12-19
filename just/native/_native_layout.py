"""The bela-native crate layout: analysis for the split and routing afterwards.

``crates/bela-native/op_crates.toml`` (coordinator-owned after the split)
lists discovery roots and default destinations, including empty reserved areas.
It is not a native-area dependency ordering. Existing module names are global
reservations; N0's path contract is ``docs/notes/native-base-n0-routing.md``.
Before the split it does not exist and every module lives in
``crates/bela-native/src/ops``.

This module is plain standard-library Python, imported by
``split_native.py``, ``new_op.py`` and ``native_split_migrate.py``.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import collections
import re
import tomllib
from dataclasses import dataclass, field

ROOT = Path(__file__).resolve().parents[2]
CRATES = ROOT / "crates"
FACADE = CRATES / "bela-native"
LAYOUT = FACADE / "op_crates.toml"

IDENT = r"[A-Za-z_][A-Za-z0-9_]*"
RESERVED_MODULES = {"mod", "registry", "__bela_modules"}


# --------------------------------------------------------------------------
# Routing (after the split)


@dataclass
class OpCrate:
    name: str  # Cargo package name
    modules: list[str] = field(default_factory=list)  # SymPy module prefixes
    role: str = "area"  # "base" or "area"

    @property
    def ident(self) -> str:
        return self.name.replace("-", "_")

    @property
    def ops_dir(self) -> Path:
        return CRATES / self.name / "src" / "ops"


def load_layout(root: Path = ROOT) -> list[OpCrate] | None:
    path = root / "crates" / "bela-native" / "op_crates.toml"
    if not path.is_file():
        return None
    data = tomllib.loads(path.read_text(encoding="utf-8"))
    layout = [
        OpCrate(c["name"], list(c.get("modules", [])), c.get("role", "area"))
        for c in data["crate"]
    ]
    validate_layout(layout)
    return layout


def validate_layout(layout: list[OpCrate]) -> None:
    """Fail closed instead of making ownership depend on TOML entry order."""
    names, prefixes = set(), set()
    bases = fallbacks = 0
    for crate in layout:
        if crate.name in names:
            raise ValueError(f"duplicate operation crate: {crate.name}")
        names.add(crate.name)
        if crate.role not in {"base", "area"}:
            raise ValueError(f"unknown operation crate role: {crate.role}")
        if crate.role == "base":
            bases += 1
            if crate.modules:
                raise ValueError("runtime base cannot own routing prefixes")
        for prefix in crate.modules:
            if not prefix or prefix.startswith("sympy.") or prefix in prefixes:
                raise ValueError(f"invalid or duplicate routing prefix: {prefix!r}")
            prefixes.add(prefix)
            fallbacks += prefix == "*"
    if bases != 1 or fallbacks != 1:
        raise ValueError("layout needs exactly one base and one '*' fallback")


def area_crate(layout: list[OpCrate], name: str) -> OpCrate:
    """An explicit implementation-owner exception, never the runtime base."""
    for crate in layout:
        if crate.name == name and crate.role == "area":
            return crate
    raise ValueError(f"unknown area crate: {name}")


def module_owners(layout: list[OpCrate], root: Path = ROOT) -> dict[str, str]:
    """Global top-level name reservations, including private/skipped sources."""
    owners = {}
    for crate in layout:
        ops = root / "crates" / crate.name / "src" / "ops"
        for entry in sorted(ops.iterdir()):
            if entry == ops / "mod.rs":
                continue
            if entry.is_file() and entry.suffix == ".rs":
                name = entry.stem
            elif entry.is_dir() and (entry / "mod.rs").is_file():
                name = entry.name
            else:
                continue
            if name in RESERVED_MODULES:
                raise ValueError(f"reserved operation module name: {name}")
            if name in owners:
                raise ValueError(
                    f"operation module name collision: {name} in {owners[name]} and {crate.name}"
                )
            owners[name] = crate.name
    return owners


def route(sympy_path: str, layout: list[OpCrate]) -> OpCrate:
    """The area crate a new operation module for `sympy_path` belongs in."""
    dotted = sympy_path.removeprefix("sympy.")
    best, best_len = None, -1
    fallback = None
    for crate in layout:
        if crate.role != "area":
            continue
        for prefix in crate.modules:
            if prefix == "*":
                fallback = crate
            elif (dotted == prefix or dotted.startswith(prefix + ".")) and len(
                prefix
            ) > best_len:
                best, best_len = crate, len(prefix)
    chosen = best or fallback
    if chosen is None:
        raise ValueError("op_crates.toml has no area crate with modules = ['*']")
    return chosen


def ops_dir_for(
    sympy_path: str, area: str = "", root: Path = ROOT, crate_name: str = ""
) -> Path:
    """Destination for a NEW module, not a command to relocate existing files.

    Prefix routing (or an explicit implementation owner) wins over an old
    directory still waiting for its area's move. Do not create an undiscovered
    nested module in an empty destination: omit --area or wait for that move.
    """
    if area and (
        not Path(area).parts
        or Path(area).is_absolute()
        or not all(re.fullmatch(IDENT, part) for part in Path(area).parts)
    ):
        raise ValueError("--area must be a relative Rust namespace below src/ops")
    layout = load_layout(root)
    if layout is None:
        if crate_name:
            raise ValueError("--crate requires op_crates.toml")
        ops = root / "crates" / "bela-native" / "src" / "ops"
    else:
        chosen = (
            area_crate(layout, crate_name) if crate_name else route(sympy_path, layout)
        )
        ops = root / "crates" / chosen.name / "src" / "ops"
    parent = ops
    for part in Path(area).parts:
        parent = parent / part
        if (
            not (parent / "mod.rs").is_file()
            and not parent.with_suffix(".rs").is_file()
        ):
            raise ValueError(
                f"undiscovered --area {area!r} in {ops}: omit --area or wait for its owner move"
            )
    return ops


def all_ops_dirs(root: Path = ROOT) -> list[Path]:
    layout = load_layout(root)
    if layout is None:
        return [root / "crates" / "bela-native" / "src" / "ops"]
    return [root / "crates" / c.name / "src" / "ops" for c in layout]


def asset_owner(asset: Path, sources: dict[str, list[Path]]) -> str:
    """An included non-Rust sibling travels with its consuming crate.

    Fail closed when no owner exists or distinct crates share the asset;
    silently leaving it in the facade would make the split uncompilable.
    """
    needles = (f'"{asset.name}"', f'"/src/ops/{asset.name}"')
    owners = {
        crate
        for crate, files in sources.items()
        if any(
            any(needle in file.read_text(encoding="utf-8") for needle in needles)
            for file in files
        )
    }
    if len(owners) != 1:
        raise ValueError(
            f"included asset {asset.name} needs one owning crate, got {sorted(owners)}"
        )
    return owners.pop()


VIS_RE = re.compile(r"\bpub\((?:crate|super|self|in\s+[A-Za-z_:\s]+)\)")
MOD_RE = re.compile(r"^(\s*)mod(\s+[A-Za-z_][A-Za-z0-9_]*\s*;)", re.MULTILINE)
POLICY_RE = re.compile(r"^// native-module: (private|crate)\s*$", re.MULTILINE)


MACRO_USE_RE = re.compile(
    r"^(\s*)pub\(crate\)(\s+use\s+([A-Za-z_][A-Za-z0-9_]*)\s*;)", re.MULTILINE
)


def publicize(text: str) -> str:
    """Restricted visibilities and private `mod x;` become `pub`: after the
    split, operation crates use each other's (and the base crate's) items.
    `pub(crate) use name;` of a local `macro_rules!` stays (it cannot be pub)."""
    macros = set(re.findall(r"macro_rules!\s*([A-Za-z_][A-Za-z0-9_]*)", text))
    text = MACRO_USE_RE.sub(
        lambda m: (
            m.group(0) if m.group(3) in macros else m.group(1) + "pub" + m.group(2)
        ),
        text,
    )
    text = VIS_RE.sub(
        lambda m: m.group(0) if _is_macro_reexport(text, m, macros) else "pub", text
    )
    text = MOD_RE.sub(r"\1pub mod\2", text)
    return POLICY_RE.sub("// native-module: pub", text)


def _is_macro_reexport(text: str, m: re.Match, macros: set[str]) -> bool:
    rest = text[m.end() : m.end() + 80]
    u = re.match(r"\s+use\s+([A-Za-z_][A-Za-z0-9_]*)\s*;", rest)
    return bool(u and u.group(1) in macros)


# --------------------------------------------------------------------------
# Lane ownership


def ownership(root: Path = ROOT) -> dict[str, str]:
    owners = {}
    text = (root / "docs/plan/lane-ownership.md").read_text(encoding="utf-8")
    for line in text.splitlines():
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        if len(cells) == 2 and cells[0] in ("A", "B", "C", "D", "E"):
            for module in cells[1].split(","):
                owners[module.strip()] = cells[0]
    return owners


def owner_of(dotted: str, owners: dict[str, str]) -> str:
    best, best_len = "T", -1
    for module, lane in owners.items():
        if (dotted == module or dotted.startswith(module + ".")) and len(
            module
        ) > best_len:
            best, best_len = lane, len(module)
    return best


# --------------------------------------------------------------------------
# Module graph of the pre-split crate


def strip_comments(text: str) -> str:
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.DOTALL)
    text = re.sub(r"//[^\n]*", "", text)
    return text


def strip_strings(text: str) -> str:
    text = re.sub(r"'(?:[^'\\\n]|\\.[^']*)'", "' '", text)
    out, i, n = [], 0, len(text)
    while i < n:
        m = re.compile(r'(?<![A-Za-z0-9_])(b?r)(#*)"|"').search(text, i)
        if not m:
            out.append(text[i:])
            break
        out.append(text[i : m.start()])
        if m.group(1):
            end = text.find('"' + m.group(2), m.end())
            i = n if end < 0 else end + 1 + len(m.group(2))
        else:
            j = m.end()
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            i = j + 1
        out.append('""')
    return "".join(out)


def module_path(src: Path, file: Path) -> tuple[str, ...]:
    parts = list(file.relative_to(src).with_suffix("").parts)
    if parts[-1] in ("mod", "lib"):
        parts.pop()
    return tuple(parts)


def _brace_items(text: str, start: int) -> list[list[str]]:
    depth, i, buf, items = 0, start, "", []
    while i < len(text):
        c = text[i]
        if c == "{":
            depth += 1
            if depth == 1:
                i += 1
                continue
        elif c == "}":
            depth -= 1
            if depth == 0:
                items.append(buf)
                break
        if depth == 1 and c == ",":
            items.append(buf)
            buf = ""
        else:
            buf += c
        i += 1
    out = []
    for item in items:
        m = re.match(rf"\s*({IDENT}(?:\s*::\s*{IDENT})*)", item)
        if m:
            out.append([s.strip() for s in m.group(1).split("::")])
    return out


@dataclass
class Graph:
    src: Path
    files: dict[tuple[str, ...], Path]
    edges: dict[tuple[str, ...], set[tuple[str, ...]]]
    lines: dict[tuple[str, ...], int]


def build_graph(src: Path) -> Graph:
    files = {module_path(src, f): f for f in sorted(src.rglob("*.rs"))}
    known = set(files)

    def lookup(path):
        for k in range(len(path), 0, -1):
            if tuple(path[:k]) in known:
                return tuple(path[:k])
        return None

    def resolve(cur, segs):
        if segs[0] == "crate":
            return lookup(list(segs[1:]))
        # Inside inline `mod tests { ... }` blocks `super` climbs one level
        # less than the file path suggests: when the plain reading names no
        # module, retry as if nested one or two inline modules deep.
        best = None
        for extra in range(3):
            base = list(cur) + ["<inline>"] * extra
            i = 0
            while i < len(segs) and segs[i] in ("super", "self"):
                if segs[i] == "super":
                    base = base[:-1]
                i += 1
            if "<inline>" in base:
                continue
            found = lookup(base + list(segs[i:]))
            rest = len(base + list(segs[i:]))
            if found and (len(found) >= len(base) + 1 or len(found) == rest):
                return found
            best = best or found
        return best

    edges: dict[tuple[str, ...], set[tuple[str, ...]]] = collections.defaultdict(set)
    lines = {}
    for mod, file in files.items():
        raw = file.read_text(encoding="utf-8")
        lines[mod] = raw.count("\n") + 1
        text = strip_strings(strip_comments(raw))
        targets = set()
        for m in re.finditer(
            rf"\b(crate|super|self)((?:\s*::\s*{IDENT})*)\s*::\s*\{{", text
        ):
            prefix = [m.group(1)] + [
                s.strip() for s in m.group(2).split("::") if s.strip()
            ]
            for sub in _brace_items(text, m.end() - 1):
                targets.add(resolve(mod, prefix + sub))
        for m in re.finditer(rf"\b(crate|super|self)((?:\s*::\s*{IDENT})+)", text):
            segs = [m.group(1)] + [
                s.strip() for s in m.group(2).split("::") if s.strip()
            ]
            targets.add(resolve(mod, segs))
        if re.search(r"use\s+crate::ops\s*;", text):
            for m in re.finditer(rf"(?<![:\w])ops((?:::{IDENT})+)", text):
                segs = ["crate", "ops"] + [s for s in m.group(1).split("::") if s]
                targets.add(resolve(mod, segs))
        # `use crate::ops::polys;` then `polys::x` is already an edge to polys.
        for m in re.finditer(
            rf"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+({IDENT})\s*;", text, re.MULTILINE
        ):
            targets.add(resolve(mod, ["self", m.group(1)]))
        targets.discard(None)
        targets.discard(mod)
        edges[mod] = targets
    return Graph(src, files, edges, lines)


def unit_of(mod: tuple[str, ...]) -> str:
    """`base` for modules outside `ops`, `ops` for `ops/mod.rs`, else the
    top-level operation module's name."""
    if not mod or mod[0] != "ops":
        return "<base>"
    if len(mod) == 1:
        return "<ops>"
    return mod[1]


SYMPY_RE = re.compile(r'"sympy\.([a-z_][a-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*)')


@dataclass
class Units:
    size: collections.Counter
    deps: dict[str, set[str]]
    lane: dict[str, str]
    files: dict[str, list[Path]]
    colocated: dict[str, str] = field(default_factory=dict)


def analyse(src: Path, root: Path = ROOT) -> Units:
    graph = build_graph(src)
    owners = ownership(root)
    size: collections.Counter = collections.Counter()
    files: dict[str, list[Path]] = collections.defaultdict(list)
    votes: dict[str, collections.Counter] = collections.defaultdict(collections.Counter)
    for mod, file in graph.files.items():
        u = unit_of(mod)
        size[u] += graph.lines[mod]
        files[u].append(file)
        if u.startswith("<"):
            continue
        for m in SYMPY_RE.finditer(file.read_text(encoding="utf-8")):
            votes[u][owner_of(m.group(1), owners)] += 1
    colocated: dict[str, str] = {}
    deps: dict[str, set[str]] = collections.defaultdict(set)
    for a, targets in graph.edges.items():
        ua = unit_of(a)
        for b in targets:
            ub = unit_of(b)
            if ua != ub and ub != "<ops>":
                deps[ua].add(ub)
    # `#[path = "helper.rs"]` / `include!("helper.rs")` siblings (flagged
    # `skip` in module_flags.txt) travel with the module that includes them.
    for u, fs in list(files.items()):
        if u.startswith("<"):
            continue
        for f in list(fs):
            text = f.read_text(encoding="utf-8")
            for m in re.finditer(
                r'(?:#\[path\s*=\s*|include!\(\s*)"([A-Za-z0-9_]+)\.rs"', text
            ):
                h = m.group(1)
                if h in size and h != u:
                    size[u] += size.pop(h)
                    files[u] += files.pop(h)
                    deps[u] |= deps.pop(h, set())
                    votes[u] += votes.pop(h, collections.Counter())
                    for d in deps.values():
                        if h in d:
                            d.discard(h)
                            d.add(u)
                    deps[u].discard(u)
                    colocated[h] = u
    lane = {}
    for u in size:
        if u.startswith("<"):
            continue
        v = votes.get(u)
        lane[u] = max(sorted(v), key=lambda k: v[k]) if v else "T"
    return Units(size, deps, lane, files, colocated)
