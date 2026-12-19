# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Scaffold a shared native function, or adopt an existing registration in place."""

import argparse
import re
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCHEMA = Path("crates/bela-operation-schema/src")
ROW = re.compile(r'^    \("([^"]+)", \d+, "([^"]+)", "([^"]+)"')
NAME = r"[a-z][a-z0-9_]*"
SMOKE = "NEW_OP_SMOKE_ONLY"


def scaffold(root, name, qualified, owner=None, shard=None, *, adopt=False):
    if not re.fullmatch(NAME, name) or not re.fullmatch(
        r"(?:sympy|sympy_bela)(?:\.[A-Za-z_][A-Za-z0-9_]*){2,}", qualified
    ):
        raise ValueError("use a lower_snake_case name and a qualified sympy/bela path")

    shards = {
        p.stem.removesuffix("_rows"): p for p in (root / SCHEMA).glob("*_rows.rs")
    }
    rows = [
        (path, line, match)
        for path in shards.values()
        for line in path.read_text(encoding="utf-8").splitlines()
        if (match := ROW.match(line))
    ]
    matches = [entry for entry in rows if entry[2][3] == qualified]
    if not adopt and (matches or any(row[2][2] == name for row in rows)):
        raise ValueError("name or qualified path already registered (see --adopt)")

    metadata = f'; "{name}", Pending, Unverified),'
    files = {}
    if adopt:
        if owner or shard:
            raise ValueError("--adopt keeps the existing owner and shard")
        candidates = [entry for entry in matches if entry[2][2] == name]
        if len(candidates) != 1:
            raise ValueError("--adopt needs one existing, not-yet-adopted row")
        path, old, match = candidates[0]
        # Locate the metadata separator after the identity, not inside a
        # condition string. Preserve the coordinates and any receiver.
        identity, separator, existing = old[match.end():].partition("; ")
        if separator:
            if not existing.startswith("Classified(") or not existing.endswith(
                ", Unverified),"
            ):
                raise ValueError("--adopt needs one existing, not-yet-adopted row")
            new = f'{old[:match.end()]}{identity}; "{name}", {existing}'
        else:
            new = old[:-2] + metadata
        text = path.read_text(encoding="utf-8").replace(old, new, 1)
    else:
        if not owner or shard not in shards:
            raise ValueError(
                "select --owner and --shard (one of: " + ", ".join(sorted(shards)) + ")"
            )
        layout = root / "crates/bela-native/op_crates.toml"
        owners = {
            entry["name"]
            for entry in tomllib.loads(layout.read_text(encoding="utf-8"))["crate"]
        }
        if owner not in owners:
            raise ValueError(f"unknown native owner: {owner}")
        group = f"contrib_{name}"
        if any(match[1] == group for _, _, match in rows):
            raise ValueError(f"registration group already exists: {group}")
        files[root / f"crates/{owner}/src/ops/{group}.rs"] = f'''use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{{Op, Ty}};
use crate::value::Value;

pub static OP: Op = Op::function("{name}", "{qualified}", &[], Ty::Any, run);

crate::register_ops! {{ OP }}

fn run(_ctx: &Ctx<'_>, _args: &Args) -> Result<Value> {{
    Err(bela_core::Error::NotImplemented("{name}: implement the kernel".into()).into())
}}
'''
        path = shards[shard]
        lines = path.read_text(encoding="utf-8").splitlines(keepends=True)
        # Legacy groups come first, then discovered groups in logical path order.
        index = next(
            (
                i
                for i, line in enumerate(lines)
                if (match := ROW.match(line))
                and "::GROUP_" not in match[1]
                and match[1] > group
            ),
            len(lines) - 1,
        )
        if lines[-1].strip() != "}":
            raise ValueError(f"unexpected schema row format: {path}")
        lines.insert(index, f'    ("{group}", 0, "{name}", "{qualified}"{metadata}\n')
        text = "".join(lines)

    files[
        root / f"crates/bela-native/src/unit_tests/contributed/{name}.rs"
    ] = f'''// {SMOKE}: replace with a behavior assertion using bind and Op::run.
#[test]
fn test_{name}() {{
    let op = crate::find("{name}").expect("shared registration");
    assert_eq!(op.sympy, "{qualified}");
}}
'''
    files[
        root / f"tests/py/native_ops/test_{name}.py"
    ] = f'''# {SMOKE}: exercise meaningful inputs and errors, then remove this marker.
from sympy_bela._sympy_bela import _native_function


def test_{name}():
    assert callable(_native_function("{name}"))
'''
    for file in files:
        if file.exists():
            raise ValueError(f"refusing to overwrite {file.relative_to(root)}")
    for file, content in files.items():
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(content, encoding="utf-8", newline="\n")
    path.write_text(text, encoding="utf-8", newline="\n")
    return [*files, path]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name", help="new function name (lower_snake_case)")
    parser.add_argument(
        "--qualified", required=True, help="qualified compatibility name"
    )
    parser.add_argument("--owner", help="owning native crate from op_crates.toml")
    parser.add_argument("--shard", help="schema shard (file stem before _rows.rs)")
    parser.add_argument(
        "--adopt", action="store_true", help="keep an existing Op and its slot"
    )
    args = parser.parse_args(argv)
    try:
        paths = scaffold(ROOT, **vars(args))
    except (ValueError, OSError) as error:
        parser.error(str(error))
    for path in paths:
        print(path.relative_to(ROOT))
    print("Run the smoke tests, then replace them and classify the side conditions.")


if __name__ == "__main__":
    main()
