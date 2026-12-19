# /// script
# requires-python = ">=3.12"
# ///
"""Carry a lane's unmerged bela-native files across the crate split.

After the split lands on `gated`, merge it as usual (`git merge gated`): git's
rename detection carries your edits of moved files to their new crates. Files
you *added* under ``crates/bela-native/src`` before the split stay at the
old path, where nothing compiles them (the facade's build.rs refuses to build
with strays). This helper moves them:

    just native-split-migrate            # show what would move
    just native-split-migrate --write    # git mv (and publicize) them; commit after
    just native-split-migrate --map crates/bela-native/src/ops/foo.rs

- a new top-level operation module goes to the area crate owning the SymPy
  modules its descriptors name (as `just new-op` routes). Mixed owners require
  a reviewed ``--crate`` exception, never dependency-order promotion;
- a new file under an existing directory (``ops/polys/x.rs``) goes to the
  crate holding that directory;
- a generic runtime file outside ``ops`` goes to base at the same path;
  an area-owned helper needs an explicit ``--crate`` contribution.

`--map` prints the new location of any old path (moved by the split or not).
This repairs pre-split facade strays only; it does not execute N3–N17 moves.
Those follow ``docs/notes/native-base-n0-routing.md``. Cross-area helper use
requires a runtime/support seam or table lookup, not a new dependency staircase.
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse
import re
import subprocess

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))
from just.native import _native_layout as L

ROOT = L.ROOT
OLD = "crates/bela-native/src"
FACADE_OWN = {"lib.rs", "hooks.rs", "legacy.rs", "ops/mod.rs"}


def tracked(prefix: str) -> list[str]:
    out = subprocess.run(
        ["git", "ls-files", "--", prefix],
        cwd=ROOT,
        check=True,
        text=True,
        capture_output=True,
        encoding="utf-8",
    ).stdout
    return out.split()


def where_is(layout: list[L.OpCrate]) -> dict[str, str]:
    """Global name reservations: a duplicate is an error, not first-wins."""
    return L.module_owners(layout, ROOT)


def destination(
    rel: str, layout: list[L.OpCrate], homes: dict[str, str], crate_name: str = ""
) -> str:
    """New repo-relative path for `crates/bela-native/src/<rel>`."""
    if crate_name:
        L.area_crate(layout, crate_name)
    base = next(c.name for c in layout if c.role == "base")
    parts = rel.split("/")
    if parts[0] != "ops" or len(parts) == 1:
        return f"crates/{crate_name or base}/src/{rel}"
    top = parts[1].removesuffix(".rs")
    if len(parts) == 2 and Path(parts[1]).suffix != ".rs":
        sources = {crate.name: list(crate.ops_dir.rglob("*.rs")) for crate in layout}
        owner = L.asset_owner(ROOT / OLD / rel, sources)
        if crate_name and crate_name != owner:
            raise ValueError(f"asset {rel} belongs to its consumer {owner}")
        return f"crates/{owner}/src/{rel}"
    if top in homes:
        if crate_name and crate_name != homes[top]:
            raise ValueError(
                f"{top} is reserved by {homes[top]}; --crate never relocates it"
            )
        return f"crates/{homes[top]}/src/{rel}"
    unit = [
        f
        for f in [
            ROOT / OLD / "ops" / f"{top}.rs",
            *(ROOT / OLD / "ops" / top).rglob("*.rs"),
        ]
        if f.is_file()
    ]
    text = "\n".join(f.read_text(encoding="utf-8") for f in unit)
    owners = {L.route(m.group(1), layout).name for m in L.SYMPY_RE.finditer(text)}
    if len(owners) > 1 and not crate_name:
        raise ValueError(
            f"{top} has mixed owners {sorted(owners)}; split it or review --crate"
        )
    choice = crate_name or (next(iter(owners)) if owners else L.route("", layout).name)
    used = set(re.findall(r"\bops::([a-z_][a-z0-9_]*)", L.strip_comments(text)))
    used |= set(re.findall(r"\bsuper::([a-z_][a-z0-9_]*)", L.strip_comments(text)))
    backedges = {homes[u] for u in used if u in homes and u != top} - {base, choice}
    if backedges:
        raise ValueError(
            f"{top} needs area helpers from {sorted(backedges)}; split the helper seam"
        )
    return f"crates/{choice}/src/{rel}"


def main() -> None:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("--write", action="store_true", help="git mv the files")
    ap.add_argument("--map", nargs="*", help="print the new location of old paths")
    ap.add_argument(
        "--crate",
        dest="crate_name",
        default="",
        help="reviewed implementation-owner exception",
    )
    args = ap.parse_args()
    layout = L.load_layout()
    if layout is None:
        sys.exit("not split yet: crates/bela-native/op_crates.toml is missing")
    homes = where_is(layout)

    if args.map:
        for old in args.map:
            old = old.replace("\\", "/")
            rel = old.removeprefix(OLD + "/")
            if not old.startswith(OLD + "/"):
                print(f"{old} -> {old} (not under {OLD})")
                continue
            parts = rel.split("/")
            if parts[0] == "ops" and len(parts) > 1:
                top = parts[1].removesuffix(".rs")
                crate = homes.get(top)
                if crate:
                    if args.crate_name and args.crate_name != crate:
                        sys.exit(
                            f"{top} is reserved by {crate}; --crate never relocates it"
                        )
                    print(f"{old} -> crates/{crate}/src/{rel}")
                    continue
            if (ROOT / old).exists():
                print(f"{old} -> {destination(rel, layout, homes, args.crate_name)}")
            else:
                base = next(c.name for c in layout if c.role == "base")
                guess = (
                    f"crates/{base}/src/{rel}"
                    if parts[0] != "ops"
                    else "(new module: run without --map)"
                )
                print(f"{old} -> {guess}")
        return

    strays = []
    for path in tracked(OLD):
        rel = path.removeprefix(OLD + "/")
        if rel in FACADE_OWN or rel.startswith(("ops/registry/", "unit_tests/")):
            continue
        strays.append(rel)
    if not strays:
        print("nothing to move: no unmerged files under crates/bela-native/src")
        return
    moves = [
        (f"{OLD}/{rel}", destination(rel, layout, homes, args.crate_name))
        for rel in sorted(strays)
    ]
    for old, new in moves:
        print(f"{old} -> {new}")
    if not args.write:
        print("\n(plan only; pass --write)")
        return
    for old, new in moves:
        (ROOT / new).parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["git", "mv", old, new], cwd=ROOT, check=True)
        path = ROOT / new
        text = path.read_text(encoding="utf-8")
        new_text = L.publicize(text)
        if new_text != text:
            path.write_text(new_text, encoding="utf-8")
    print(f"\nmoved {len(moves)} file(s); build, then commit")


if __name__ == "__main__":
    main()
