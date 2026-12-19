# /// script
# requires-python = ">=3.12"
# ///
"""Rebuild the bundled CODATA 2022 dataset from its pinned local ASCII table."""

import argparse
import hashlib
import re
from decimal import Decimal
from pathlib import Path

DATA = Path(__file__).resolve().parents[1] / "crates/bela-physics/data/codata"
SHA256 = "77fb90e66c40db3e6eb16630bc9c88e4c7c8beddbe5e71be406f2f26e3f67e67"
DEFINED = {
    "Avogadro constant",
    "Boltzmann constant",
    "elementary charge",
    "hyperfine transition frequency of Cs-133",
    "luminous efficacy",
    "Planck constant",
    "speed of light in vacuum",
}
DECIMAL = re.compile(r"[+-]?\d+(?:\.\d+)?(\.\.\.)?(?:e[+-]?\d+)?\Z")


def convert(data: bytes) -> bytes:
    if hashlib.sha256(data).hexdigest() != SHA256:
        raise ValueError(
            "not the pinned NIST CODATA 2022 source snapshot (SHA-256 mismatch)"
        )
    lines = data.decode("ascii").splitlines()
    separator = next(i for i, line in enumerate(lines) if line.startswith("---"))
    rows = {}
    for line in lines[separator + 1 :]:
        name = line[:60].strip()
        value = line[60:85].replace(" ", "")
        uncertainty = line[85:110].strip().replace(" ", "")
        unit = line[110:].strip()
        number = DECIMAL.fullmatch(value)
        exact = uncertainty == "(exact)"
        defined = name in DEFINED
        if exact:
            uncertainty = "0"
        error = DECIMAL.fullmatch(uncertainty)
        if (
            not name
            or name.lower() in rows
            or not number
            or not error
            or error[1]
            or bool(number[1])
            and not exact
            or defined
            and (not exact or bool(number[1]))
            or (not exact and Decimal(uncertainty) <= 0)
        ):
            raise ValueError(f"invalid CODATA row: {line!r}")
        rows[name.lower()] = (
            name,
            value,
            uncertainty,
            unit,
            exact,
            defined,
            bool(number[1]),
        )
    if len(rows) != 355 or not DEFINED <= {row[0] for row in rows.values()}:
        raise ValueError("incomplete CODATA table")
    return "".join(
        f"{name}\t{value}\t{unc}\t{unit}\t{int(exact)}\t{int(defined)}\t{int(truncated)}\n"
        for name, value, unc, unit, exact, defined, truncated in sorted(rows.values())
    ).encode("ascii")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "source", type=Path, nargs="?", default=DATA / "2022-source.txt"
    )
    parser.add_argument("--check", action="store_true", help="verify without rewriting")
    args = parser.parse_args()
    generated = convert(args.source.read_bytes())
    output = DATA / "2022.tsv"
    if args.check:
        if output.read_bytes() != generated:
            parser.error(f"{output} differs from the regenerated table")
    else:
        output.write_bytes(generated)


if __name__ == "__main__":
    main()
