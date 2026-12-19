# /// script
# requires-python = ">=3.12"
# ///
"""Split crates/bela-native into a base crate, operation crates and a facade.

Deterministic and re-runnable on any up-to-date tree that has not been split
yet (design: docs/notes/native-split-2026-11.md):

    uv run just/native/split_native.py            # print the plan (dry run)
    uv run just/native/split_native.py --json F   # also write the plan as JSON
    uv run just/native/split_native.py --apply    # git mv + generated files; commit after

Layout, computed from the module graph of the tree it runs on:

- ``bela-native-base``: everything outside ``src/ops``, ``ops/polys`` and
  every operation module that code reaches (its dependency closure).
- Area crates (``bela-native-<area>``): the remaining top-level operation
  modules, assigned by the SymPy modules their descriptors name (lane
  ownership from docs/plan/lane-ownership.md, the unowned rest split in
  two). The crates are ordered so that every cross-area use points down;
  the few modules a lower area uses are promoted into the base crate.
- ``bela-native`` (facade): ``ops/registry`` (the legacy groups), the
  concatenated operation table and the class groups, re-exporting the base
  crate, so bela-py, bela-capi and bela-holonomic do not change.

Edits beyond moves: restricted visibilities (``pub(crate)``, ``pub(super)``,
``pub(in ..)``) and private ``mod x;`` declarations in moved files become
``pub`` (the crates use each other's items), generated module lists keep
cfg/skip flags only, the base crate reaches the table and class groups
through link-time hooks the facade defines, and path references in tooling
are updated. Nothing else in the moved sources changes.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import collections
import itertools
import json
import re
import shutil
import subprocess

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))
from just.native import _native_layout as L
from just.native import _native_split_tests as unit_tests

ROOT = L.ROOT
NATIVE = ROOT / "crates" / "bela-native"
SRC = NATIVE / "src"
TEMPLATES = Path(__file__).resolve().parents[2] / "just/_native_split"

BASE = "bela-native-base"
FACADE_UNITS = {"registry"}
# Units forced into the base crate (in addition to the computed closure):
# polys is reached from the value model; others go here when they implement
# base traits for base types (orphan rule) or add inherent impls to them.
PIN_BASE = {"polys"}

# Area crates: (name, description, lanes, extra SymPy module prefixes).
# Lanes take their modules from docs/plan/lane-ownership.md at split time;
# `*` is the fallback for everything unowned.
AREAS = [
    ("bela-native-physics", "physics", ["A"], []),
    (
        "bela-native-discrete",
        "quantum, statistics, tensors, combinatorics, sets, logic",
        ["B"],
        [],
    ),
    (
        "bela-native-core-ops",
        "core, polynomial helpers, diffgeom, holonomic",
        ["C", "D"],
        [],
    ),
    ("bela-native-codegen", "codegen, vector, geometry, categories", ["E"], []),
    (
        "bela-native-calculus",
        "solvers, integrals, series, simplification, functions, matrices",
        [],
        [
            "solvers",
            "integrals",
            "series",
            "simplify",
            "functions",
            "concrete",
            "calculus",
            "matrices",
            "ode",
        ],
    ),
    ("bela-native-misc", "everything unowned", [], ["*"]),
]

EXPECTED_MACROS = {
    "register_ops!",
    "register_classes!",
    "register_shapes!",
    "register_class_attrs!",
    "register_value_attrs!",
    "register_node_kinds!",
}


def run(*cmd: str) -> str:
    return subprocess.run(
        cmd,
        cwd=ROOT,
        check=True,
        text=True,
        capture_output=True,
        encoding="utf-8",
    ).stdout


# --------------------------------------------------------------------------
# Plan


def area_prefixes(owners: dict[str, str]) -> list[tuple[str, list[str]]]:
    out = []
    for name, _desc, lanes, extra in AREAS:
        mods = sorted(m for m, lane in owners.items() if lane in lanes) + extra
        out.append((name, mods))
    return out


def crate_of_sympy(dotted: str, prefixes) -> str:
    best, best_len, fallback = None, -1, None
    for name, mods in prefixes:
        for p in mods:
            if p == "*":
                fallback = name
            elif (dotted == p or dotted.startswith(p + ".")) and len(p) > best_len:
                best, best_len = name, len(p)
    return best or fallback


def closure(seeds, deps, stop) -> set[str]:
    out, stack = set(), list(seeds)
    while stack:
        u = stack.pop()
        if u in out or u in stop:
            continue
        out.add(u)
        stack.extend(deps.get(u, ()))
    return out


def plan(src: Path = SRC) -> dict:
    units = L.analyse(src)
    owners = L.ownership()
    prefixes = area_prefixes(owners)
    stop = {"<base>", "<ops>"} | FACADE_UNITS
    for u, ds in units.deps.items():
        if u not in FACADE_UNITS and FACADE_UNITS & ds and u != "<ops>":
            raise SystemExit(f"{u} uses {FACADE_UNITS & ds}; move that use first")
    base = closure(set(units.deps["<base>"]) | PIN_BASE, units.deps, stop)
    rest = sorted(u for u in units.size if u not in base and u not in stop)

    home = {}
    for u in rest:
        votes = collections.Counter()
        for f in units.files[u]:
            for m in L.SYMPY_RE.finditer(f.read_text(encoding="utf-8")):
                votes[crate_of_sympy(m.group(1), prefixes)] += 1
        home[u] = (
            max(sorted(votes), key=lambda k: votes[k])
            if votes
            else crate_of_sympy("", prefixes)
        )

    names = [a[0] for a in AREAS]
    best = None
    for order in itertools.permutations(names):
        pos = {n: i for i, n in enumerate(order)}
        promoted: set[str] = set()
        while True:
            remaining = [u for u in rest if u not in promoted]
            viol = {
                v
                for u in remaining
                for v in units.deps.get(u, ())
                if v in home and v not in promoted and pos[home[v]] > pos[home[u]]
            }
            if not viol:
                break
            promoted |= closure(viol, units.deps, stop | base | promoted)
        cost = sum(units.size[u] for u in promoted)
        key = (cost, [names.index(n) for n in order])
        if best is None or key < best[0]:
            best = (key, order, promoted)
    _, order, promoted = best
    base |= promoted
    crates = {BASE: sorted(base)}
    for name in order:
        crates[name] = sorted(u for u in rest if home[u] == name and u not in promoted)
    sizes = {
        BASE: units.size["<base>"]
        + units.size["<ops>"]
        + sum(units.size[u] for u in base)
    }
    for name in order:
        sizes[name] = sum(units.size[u] for u in crates[name])
    sizes["bela-native"] = sum(units.size[u] for u in FACADE_UNITS)
    for helper, owner in units.colocated.items():
        for us in crates.values():
            if owner in us:
                us.append(helper)
                us.sort()
    return {
        "order": [BASE, *order],
        "crates": crates,
        "lines": sizes,
        "promoted": sorted(promoted),
        "prefixes": dict(prefixes),
        "descriptions": {a[0]: a[1] for a in AREAS},
        "deps": {u: sorted(d) for u, d in units.deps.items()},
    }


def lower_areas(p: dict, name: str) -> list[str]:
    order = p["order"]
    return [n for n in order[1 : order.index(name)] if p["crates"][n]]


def needed_lower(p: dict, name: str) -> list[str]:
    """Lower area crates `name` actually uses (Cargo dependencies)."""
    where = {u: c for c, us in p["crates"].items() for u in us}
    used = set()
    for u in p["crates"][name]:
        for v in p["deps"].get(u, ()):
            c = where.get(v)
            if c and c not in (BASE, name):
                used.add(c)
    return [n for n in lower_areas(p, name) if n in used]


# --------------------------------------------------------------------------
# Apply

publicize = L.publicize


def unit_paths(ops: Path, unit: str) -> list[Path]:
    return [p for p in (ops / f"{unit}.rs", ops / unit) if p.exists()]


def git_mv(src: Path, dst: Path) -> None:
    dst.parent.mkdir(parents=True, exist_ok=True)
    run("git", "mv", str(src.relative_to(ROOT)), str(dst.relative_to(ROOT)))


def cargo_toml(
    name: str, description: str, deps: list[str], extra: str, dev: bool
) -> str:
    """`dev`: an operation crate, whose unit tests run in the facade."""
    lines = [
        "[package]",
        f'name = "{name}"',
        f'description = "{description}"',
        "version.workspace = true",
        "edition.workspace = true",
        "rust-version.workspace = true",
        "license.workspace = true",
        "publish = false",
        "",
        "[lib]",
        "doctest = false",
        *(["test = false"] if dev else []),
        "",
        "[dependencies]",
        *[f"{d}.workspace = true" for d in deps],
        extra.rstrip("\n"),
        "",
    ]
    lines += ["[lints]", "workspace = true", ""]
    return "\n".join(lines)


def external_deps(original: str) -> str:
    body = original.split("[dependencies]", 1)[1].split("\n[", 1)[0]
    return "\n".join(line for line in body.strip().splitlines() if line.strip()) + "\n"


def flags_for(legacy: str, units: set[str]) -> str:
    out = [
        "# cfg/skip only (privacy is pub after the split); per-file comments override."
    ]
    for line in legacy.splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        parts = line.split()
        if parts[0] not in units:
            continue
        vis = "skip" if parts[1] == "skip" else "pub"
        if vis == "pub" and len(parts) == 2:
            continue
        out.append(" ".join([parts[0], vis, *parts[2:]]))
    return "\n".join(out) + "\n"


def ops_reexports(ops_mod: str) -> dict[str, list[str]]:
    """`pub use unit::...;` lines of the old ops/mod.rs, by unit."""
    out = collections.defaultdict(list)
    for m in re.finditer(r"^pub use ([a-z_0-9]+)::[^;]+;\s*$", ops_mod, re.MULTILINE):
        out[m.group(1)].append(m.group(0).strip())
    return out


BASE_OPS_MOD = """\
//! The operation modules every other crate builds on, and the operation
//! table as the base crate sees it.
//!
//! The table itself is assembled by the facade crate (`bela-native`), which
//! depends on every operation crate; the base crate reads it through the
//! link-time hook below, so `crate::ops::{{TABLE, find, methods_of}}` keep
//! working here. Operation modules are discovered from `src/ops` by build.rs.

use crate::op::Op;
{reexports}
unsafe extern "Rust" {{
    /// Every operation, in installation order (defined by `bela-native`).
    #[link_name = "bela_native_op_table"]
    pub safe static TABLE: &'static [&'static Op];
}}

/// The operation named `name` (`"limit"`, `"Expr.series"`) or with SymPy's
/// qualified name (`"sympy.series.limits.limit"`).
pub fn find(name: &str) -> Option<&'static Op> {{
    TABLE
        .iter()
        .copied()
        .find(|op| op.name == name || op.sympy == name)
}}

/// The methods of class `class` (`"Expr"`), in table order.
pub fn methods_of(class: &str) -> impl Iterator<Item = &'static Op> + '_ {{
    TABLE
        .iter()
        .copied()
        .filter(move |op| op.receiver == Some(class))
}}

/// This crate's own test build has no facade: it defines the hook from its
/// own modules' `register_ops!` groups.
#[cfg(test)]
mod table_for_tests {{
    use super::Op;
    include!(concat!(env!("OUT_DIR"), "/registered_ops_for_tests.rs"));

    const fn table_len(groups: &[&[&Op]]) -> usize {{
        let (mut n, mut i) = (0, 0);
        while i < groups.len() {{
            n += groups[i].len();
            i += 1;
        }}
        n
    }}

    const fn concat_table<const N: usize>(groups: &[&[&'static Op]]) -> [&'static Op; N] {{
        let mut out = [groups[0][0]; N];
        let (mut k, mut i) = (0, 0);
        while i < groups.len() {{
            let mut j = 0;
            while j < groups[i].len() {{
                out[k] = groups[i][j];
                k += 1;
                j += 1;
            }}
            i += 1;
        }}
        out
    }}

    static ARRAY: [&Op; table_len(GROUPS)] = concat_table(GROUPS);

    #[unsafe(export_name = "bela_native_op_table")]
    static TABLE: &[&Op] = &ARRAY;
}}

include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));
"""

AREA_OPS_MOD = """\
//! Operation modules of the shared native API: {desc}.
//!
//! `crate::ops::<module>` resolves to this crate's modules first, then
//! (re-exported) the base crate's and lower operation crates'. Modules are
//! discovered from `src/ops` by build.rs; register with
//! `crate::register_ops! {{ ... }}` as before.

{globs}
{reexports}
include!(concat!(env!("OUT_DIR"), "/ops_source/__bela_modules.rs"));
"""

AREA_LIB = """\
//! Operation crate of the shared native API (`bela-native`): {desc}.
//!
//! Split from bela-native by `just/native/split_native.py`; the layout is
//! `crates/bela-native/op_crates.toml`. The base crate is re-exported at
//! the root, so `crate::object`, `crate::op`, `crate::Value`, ... resolve as
//! they did in the single crate.

pub use bela_native_base::*;
#[allow(unused_imports)]
pub use bela_native_base::{{
    register_class_attrs, register_classes, register_node_kinds, register_ops, register_shapes,
    register_value_attrs,
}};

pub mod ops;
"""

FACADE_LIB = """{doc}
pub use bela_native_base::*;

mod hooks;
pub mod ops;

pub use ops::{{TABLE as OPS, find, methods_of}};

// Unit tests of the base and operation crates that need the whole table run
// here, at their original module paths (see `src/unit_tests`).
{tests}"""

FACADE_OPS_MOD = """\
//! The operation table: every operation of the shared native API.
//!
//! The operation modules live in the base crate and the operation crates
//! (`op_crates.toml`); this facade re-exports all of them under `ops`, so
//! `bela_native::ops::<module>` paths are unchanged, and assembles the table
//! from the legacy groups (`registry`) and every crate's `register_ops!`
//! groups (collected by build.rs).

{globs}

mod registry;

pub use registry::{{OPS, TABLE, find, methods_of}};
{tests}"""

FACADE_HOOKS = """\
//! Link-time hooks: the base crate declares these statics, the facade (which
//! sees every operation crate) defines them.

#[unsafe(export_name = "bela_native_op_table")]
pub static OP_TABLE: &[&crate::op::Op] = crate::ops::TABLE;

include!(concat!(env!("OUT_DIR"), "/registered_classes.rs"));
"""

BUILD_RS = """\
//! See `build_support.rs` (shared by the bela-native crates).

#[path = "{support}"]
mod support;

fn main() {{
    println!("cargo::rerun-if-changed={support}");
    support::{entry}();
}}
"""


def test_only_units(p: dict, legacy: str) -> dict[str, str]:
    """Top-level modules compiled only for tests (`unit -> crate`)."""
    where = {u: c for c, us in p["crates"].items() for u in us}
    out = {}
    for line in legacy.splitlines():
        parts = line.split()
        if len(parts) == 3 and parts[2] == "test" and parts[0] in where:
            out[parts[0]] = where[parts[0]]
    for u, c in where.items():
        for f in unit_paths(ROOT / "crates" / c / "src" / "ops", u):
            if f.is_file() and "// native-module-cfg: test" in f.read_text(
                encoding="utf-8"
            ):
                out[u] = c
    return out


TEST_CLASSES_RE = re.compile(
    r"#\[cfg\(test\)\]\n(?:crate::)?register_classes!\s*\{(?P<body>[^}]*)\}\n"
    r"#\[cfg\(not\(test\)\)\]\n(?P<empty>pub static REGISTERED_CLASSES: &\[&ClassSpec\] = &\[\];\n)"
)


def test_only_registrations(text: str) -> str:
    """Classes a module registers only in test builds: the tests now run in the
    facade, which links the non-test base, so the facade's test build adds
    them (`REGISTERED_TEST_CLASSES`, collected by build_support.rs)."""

    def sub(m: re.Match) -> str:
        names = [n.strip() for n in m.group("body").split(",") if n.strip()]
        items = ", ".join(f"&{n}" for n in names)
        return (
            m.group("empty")
            + "/// Registered in test builds only (collected by build_support.rs).\n"
            + f"pub static REGISTERED_TEST_CLASSES: &[&ClassSpec] = &[{items}];\n"
        )

    return TEST_CLASSES_RE.sub(sub, text)


def ungate_test_hooks(text: str) -> str:
    """Test failpoints (`#[cfg(test)]` items other than modules, imports and
    registrations) are used by tests that now build in the facade against the
    non-test crate: compile them always (they are inert until a test sets
    them)."""
    lines = text.split("\n")
    out = []
    for k, line in enumerate(lines):
        if line.strip() == "#[cfg(test)]" and k + 1 < len(lines):
            nxt = lines[k + 1].strip()
            if not re.match(
                r"(pub(\([^)]*\))?\s+)?(mod|use)\s", nxt
            ) and not nxt.startswith("#["):
                continue
        out.append(line)
    return "\n".join(out)


def check_tree() -> None:
    if (NATIVE / "op_crates.toml").exists():
        raise SystemExit("already split (crates/bela-native/op_crates.toml exists)")
    if run("git", "status", "--porcelain", "--untracked-files=no").strip():
        raise SystemExit("commit or discard tracked changes first")
    build = (NATIVE / "build.rs").read_text(encoding="utf-8")
    found = set(re.findall(r'"(register_[a-z_]+!)"', build))
    if found != EXPECTED_MACROS:
        raise SystemExit(
            f"crates/bela-native/build.rs registers {sorted(found)}; "
            "update just/_native_split/build_support.rs first"
        )
    ops_mod = (SRC / "ops" / "mod.rs").read_text(encoding="utf-8")
    if "pub use registry::{OPS, TABLE, find, methods_of};" not in ops_mod:
        raise SystemExit("ops/mod.rs changed shape; update split_native.py")


def path_map(p: dict) -> dict[str, str]:
    """Old repo-relative path (file or directory) -> new path."""
    out = {}
    old = "crates/bela-native/src"
    for entry in sorted(SRC.iterdir()):
        if entry.name in ("ops", "lib.rs"):
            continue
        out[f"{old}/{entry.name}"] = f"crates/{BASE}/src/{entry.name}"
    out[f"{old}/lib.rs"] = f"crates/{BASE}/src/lib.rs"
    out[f"{old}/ops/mod.rs"] = f"crates/{BASE}/src/ops/mod.rs"
    sources = collections.defaultdict(list)
    for crate, units in p["crates"].items():
        for u in units:
            for path in unit_paths(SRC / "ops", u):
                rel = path.relative_to(SRC).as_posix()
                out[f"{old}/{rel}"] = f"crates/{crate}/src/{rel}"
                sources[crate].extend([path] if path.is_file() else path.rglob("*.rs"))
    for asset in (SRC / "ops").iterdir():
        if asset.is_file() and asset.suffix != ".rs":
            crate = L.asset_owner(asset, sources)
            rel = asset.relative_to(SRC).as_posix()
            out[f"{old}/{rel}"] = f"crates/{crate}/src/{rel}"
    return out


def rewrite_tooling_paths(mapping: dict[str, str]) -> list[str]:
    """Update exact path mentions in tracked tooling (not docs, not crates)."""
    changed = []
    files = run(
        "git", "grep", "-l", "crates/bela-native/src/", "--", ".", ":!docs", ":!crates"
    ).split()
    keys = sorted(mapping, key=len, reverse=True)
    pattern = re.compile("|".join(re.escape(k) for k in keys))
    for rel in files:
        path = ROOT / rel
        text = path.read_text(encoding="utf-8")
        new = pattern.sub(lambda m: mapping[m.group(0)], text)
        if new != text:
            path.write_text(new, encoding="utf-8")
            changed.append(rel)
    return changed


def apply(p: dict) -> None:
    check_tree()
    original_toml = (NATIVE / "Cargo.toml").read_text(encoding="utf-8")
    original_lib = (SRC / "lib.rs").read_text(encoding="utf-8")
    original_ops_mod = (SRC / "ops" / "mod.rs").read_text(encoding="utf-8")
    legacy_flags = (NATIVE / "module_flags.txt").read_text(encoding="utf-8")
    externals = external_deps(original_toml)
    mapping = path_map(p)
    reexports = ops_reexports(original_ops_mod)
    areas = [n for n in p["order"][1:] if p["crates"][n]]

    # 1. Moves.
    for old, new in mapping.items():
        git_mv(ROOT / old, ROOT / new)
    moved_files = [
        f
        for crate in [BASE, *areas]
        for f in (ROOT / "crates" / crate / "src").rglob("*.rs")
    ]

    # 2. Visibility: the crates use each other's items.
    for f in moved_files:
        text = f.read_text(encoding="utf-8")
        new = publicize(text)
        if new != text:
            f.write_text(new, encoding="utf-8")

    # 2b. Unit tests that need the whole table move to the facade.
    test_units = test_only_units(p, legacy_flags)
    for f in moved_files:
        text = f.read_text(encoding="utf-8")
        new = test_only_registrations(text)
        if new != text:
            f.write_text(new, encoding="utf-8")
    moved_tests = unit_tests.apply(ROOT, BASE, areas, test_units)
    for f in (ROOT / "crates" / c / "src" for c in [BASE, *areas]):
        for g in f.rglob("*.rs"):
            text = g.read_text(encoding="utf-8")
            new = ungate_test_hooks(text)
            if new != text:
                g.write_text(new, encoding="utf-8")
    formatted = [str(f) for f in moved_tests["dir"].rglob("*.rs")]
    subprocess.run(
        ["rustfmt", "--edition", "2024", "--config", "skip_children=true", *formatted],
        cwd=ROOT,
        check=False,
    )

    # 3. Base crate.
    base_dir = ROOT / "crates" / BASE
    lib = base_dir / "src" / "lib.rs"
    text = lib.read_text(encoding="utf-8")
    text = text.replace(
        "//! The shared native API of bela",
        "//! The base of the shared native API of bela (re-exported by `bela-native`)",
        1,
    )
    lib.write_text(text, encoding="utf-8")
    base_units = set(p["crates"][BASE])
    lines = [line for u in sorted(base_units) for line in reexports.get(u, [])]
    (base_dir / "src" / "ops" / "mod.rs").write_text(
        BASE_OPS_MOD.format(reexports="\n".join(lines) + ("\n" if lines else "")),
        encoding="utf-8",
    )
    (base_dir / "Cargo.toml").write_text(
        cargo_toml(
            BASE,
            "The shared native API's value model, binding and core operation modules (re-exported by bela-native)",
            [],
            externals,
            dev=False,
        ),
        encoding="utf-8",
    )
    (base_dir / "module_flags.txt").write_text(
        flags_for(legacy_flags, base_units), encoding="utf-8"
    )
    (base_dir / "build.rs").write_text(
        BUILD_RS.format(support="../bela-native/build_support.rs", entry="base_main"),
        encoding="utf-8",
    )

    # 4. Area crates.
    for name in areas:
        d = ROOT / "crates" / name
        desc = p["descriptions"][name]
        lower = needed_lower(p, name)
        globs = "\n".join(
            [
                "pub use bela_native_base::ops::*;",
                *[f"pub use {n.replace('-', '_')}::ops::*;" for n in lower],
            ]
        )
        units = set(p["crates"][name])
        lines = [line for u in sorted(units) for line in reexports.get(u, [])]
        (d / "src" / "ops" / "mod.rs").write_text(
            AREA_OPS_MOD.format(desc=desc, globs=globs, reexports="\n".join(lines)),
            encoding="utf-8",
        )
        (d / "src" / "lib.rs").write_text(AREA_LIB.format(desc=desc), encoding="utf-8")
        (d / "Cargo.toml").write_text(
            cargo_toml(
                name,
                f"Operation modules of the shared native API: {desc}",
                [BASE, *lower],
                externals,
                dev=True,
            ),
            encoding="utf-8",
        )
        (d / "module_flags.txt").write_text(
            flags_for(legacy_flags, units), encoding="utf-8"
        )
        (d / "build.rs").write_text(
            BUILD_RS.format(
                support="../bela-native/build_support.rs", entry="area_main"
            ),
            encoding="utf-8",
        )

    # 5. Facade.
    doc = "\n".join(
        line for line in original_lib.splitlines() if line.startswith("//!")
    )
    (SRC / "lib.rs").write_text(
        FACADE_LIB.format(doc=doc, tests=moved_tests["lib"]), encoding="utf-8"
    )
    globs = "\n".join(f"pub use {n.replace('-', '_')}::ops::*;" for n in [BASE, *areas])
    ops_tests = ("\n" + moved_tests["ops"]) if moved_tests["ops"] else ""
    (SRC / "ops" / "mod.rs").write_text(
        FACADE_OPS_MOD.format(globs=globs, tests=ops_tests), encoding="utf-8"
    )
    (SRC / "hooks.rs").write_text(FACADE_HOOKS, encoding="utf-8")
    shutil.copyfile(TEMPLATES / "build_support.rs", NATIVE / "build_support.rs")
    (NATIVE / "build.rs").write_text(
        BUILD_RS.format(support="build_support.rs", entry="facade_main"),
        encoding="utf-8",
    )
    run("git", "rm", "-q", "crates/bela-native/module_flags.txt")
    facade_toml = cargo_toml(
        "bela-native",
        "The shared native API of bela: one operation table that the Python and C adapters bind mechanically",
        [BASE, *areas],
        "",
        dev=False,
    ).replace("[lib]\ndoctest = false\n\n", "")
    # The unit tests moved here use the engine crates directly.
    facade_toml = facade_toml.replace(
        "\n[lints]", "\n[dev-dependencies]\n" + externals + "\n[lints]", 1
    )
    (NATIVE / "Cargo.toml").write_text(facade_toml, encoding="utf-8")
    layout = [
        "# The crates holding operation modules (written by just/native/split_native.py).",
        "# Order is the dependency order: a crate may use the ones above it.",
        "# `just new-op` puts a new module in the area crate owning its SymPy",
        "# module (longest prefix; `*` takes the rest).",
        "",
    ]
    for name in [BASE, *areas]:
        layout += ["[[crate]]", f'name = "{name}"']
        if name == BASE:
            layout.append('role = "base"')
        else:
            mods = ", ".join(f'"{m}"' for m in p["prefixes"][name])
            layout.append(f"modules = [{mods}]")
        layout.append("")
    (NATIVE / "op_crates.toml").write_text("\n".join(layout), encoding="utf-8")

    # 6. Workspace.
    ws = ROOT / "Cargo.toml"
    text = ws.read_text(encoding="utf-8")
    new_deps = "".join(f'{n} = {{ path = "crates/{n}" }}\n' for n in [BASE, *areas])
    text = text.replace(
        'bela-native = { path = "crates/bela-native" }\n',
        'bela-native = { path = "crates/bela-native" }\n' + new_deps,
        1,
    )
    members = "".join(f', "crates/{n}"' for n in [BASE, *areas])
    text = text.replace('"crates/bela-native"', '"crates/bela-native"' + members, 1)
    ws.write_text(text, encoding="utf-8")

    # 7. Tooling paths (including test files moved to the facade).
    for moved_from, moved_to in moved_tests["moves"]:
        rel = moved_from.relative_to(ROOT).as_posix()
        for old, new in list(mapping.items()):
            if rel == new or rel.startswith(new + "/"):
                mapping[old + rel[len(new) :]] = moved_to.relative_to(ROOT).as_posix()
                break
    changed = rewrite_tooling_paths(mapping)
    run("git", "add", "-A", "crates", "Cargo.toml", "just", "tests", *changed)
    print(
        f"applied; {moved_tests['moved']} test module(s) moved to the facade; "
        f"tooling paths updated in {len(changed)} file(s): {', '.join(changed)}"
    )


def report(p: dict) -> None:
    print("Crate layout (dependency order):")
    for name in p["order"]:
        units = p["crates"][name]
        print(f"  {name:32} {p['lines'][name]:7d} lines  {len(units):4d} modules")
    print(f"  {'bela-native (facade)':32} {p['lines']['bela-native']:7d} lines")
    if p["promoted"]:
        print(
            "Promoted into the base crate (used by a lower area):",
            ", ".join(p["promoted"]),
        )
    for name in p["order"][1:]:
        print(f"  {name} uses: {', '.join(needed_lower(p, name)) or '(base only)'}")


def main() -> None:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("--apply", action="store_true", help="perform the split")
    ap.add_argument("--json", type=Path, help="write the plan (and path map) as JSON")
    args = ap.parse_args()
    if (NATIVE / "op_crates.toml").exists():
        raise SystemExit("already split (crates/bela-native/op_crates.toml exists)")
    p = plan()
    report(p)
    if args.json:
        data = {k: v for k, v in p.items() if k != "deps"}
        data["paths"] = path_map(p)
        args.json.write_text(json.dumps(data, indent=1), encoding="utf-8")
    if args.apply:
        apply(p)


if __name__ == "__main__":
    main()
