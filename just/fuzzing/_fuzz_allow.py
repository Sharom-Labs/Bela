"""Differential fuzzer, part 3: the allowlist of differences that are not bugs.

bela aims to be an exact drop-in replacement, so outcomes are compared
exactly. Only differences that no implementation could avoid are tolerated,
and each has a reason. Everything else is a finding.

``REWRITES`` are applied to both sides' text before comparison. Structural
rules live where values are rendered (``_fuzz_ops.text``) and are listed in
``STRUCTURAL`` for the report. Findings whose SymPy outcome itself varies
between runs (``PYTHONHASHSEED`` or fresh process) are not bela bugs; the
fuzzer's confirmation step demotes them automatically (``SYMPY_UNSTABLE``).
"""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import re

# (pattern, replacement, reason)
REWRITES = [
    (
        re.compile(r"dummy_index=-?\d+"),
        "dummy_index=N",
        (
            "Dummy indices come from a global counter, so they depend on how many "
            "Dummies the process created before (history, not semantics)."
        ),
    ),
    (
        re.compile(r"_Dummy_\d+"),
        "_Dummy_N",
        "Default Dummy names embed the same global counter.",
    ),
    (
        re.compile(r"(?<!\w)Dummy_\d+"),
        "Dummy_N",
        "The same counter in a default Dummy's name as srepr shows it.",
    ),
    (
        re.compile(r" at 0x[0-9a-fA-F]+"),
        " at 0xADDR",
        "Object identity: reprs of non-Basic objects embed memory addresses.",
    ),
]

STRUCTURAL = [
    (
        (
            "Python set and dict results (free_symbols, roots, eigenvals, solve "
            "dicts) are rendered with their elements sorted by text"
        ),
        (
            "Their iteration order follows hash values, which depend on "
            "PYTHONHASHSEED and object identity; SymPy's own order varies run to run."
        ),
    ),
    (
        "Exceptions compare by type name only, never by message",
        (
            "Messages are free text; the type is the API contract (SymPy raises X, "
            "bela must raise X)."
        ),
    ),
    (
        (
            "Python/C adapter comparisons (table-c cases) skip calls whose "
            "receiver lacks the method in Python (AttributeError)"
        ),
        (
            "C names the operation explicitly and runs its body on any "
            "receiver; Python dispatches on the receiver's class. A mutated "
            "receiver of another class is not a parity question."
        ),
    ),
    (
        "Hashes are never compared",
        (
            "hash() values are implementation details; only equality is checked "
            "(the eq_rebuild operation)."
        ),
    ),
]

# Table operations never compared between bela's Python and C adapters:
# op -> reason. They are still fuzzed against SymPy.
C_SKIP = {
    "encipher_gm": (
        "Draws random numbers (the Goldwasser-Micali padding); each adapter "
        "has its own random stream, so the ciphertexts differ by design."
    ),
}
# The other crypto operations that draw from `random` (keys, padding): the
# same reason.
for _op in (
    "encipher_bg",
    "dh_private_key",
    "elgamal_private_key",
    "gm_public_key",
    "gm_private_key",
):
    C_SKIP[_op] = C_SKIP["encipher_gm"]
del _op

SYMPY_UNSTABLE = (
    "Findings where SymPy's own outcome differs across PYTHONHASHSEED values "
    "or fresh processes are reported separately as sympy-unstable, not as bela "
    "bugs: there is no single SymPy answer to match."
)


def normalize(text: str) -> str:
    for pattern, replacement, _ in REWRITES:
        text = pattern.sub(replacement, text)
    return text


def rules() -> list[dict]:
    """All allowlist entries with their reasons (for the JSON report)."""
    out = [
        {"rule": f"rewrite {p.pattern!r} -> {r!r}", "reason": why}
        for p, r, why in REWRITES
    ]
    out += [{"rule": rule, "reason": why} for rule, why in STRUCTURAL]
    out += [
        {"rule": f"no Python/C comparison of {op}", "reason": why}
        for op, why in C_SKIP.items()
    ]
    out.append({"rule": "sympy-unstable findings demoted", "reason": SYMPY_UNSTABLE})
    return out
