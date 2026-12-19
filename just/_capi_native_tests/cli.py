"""Command-line generation and bulk verification."""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import os
import subprocess

from .cases import CASES
from .config import ENTRYPOINT, PY
from .evaluation import SEEDED_POLYNOMIALS, call, reference_result, static_receiver
from .output import generated_outputs, write_outputs
from .rendering import (
    C_FUNCTIONAL,
    C_PYTHON_ONLY,
    c_parsable,
    c_string,
    c_value,
)

STATEFUL = {"seterr"}


def stateful(op: str) -> bool:
    return op in SEEDED_POLYNOMIALS or op in STATEFUL or "random" in op or "seed" in op


def main() -> None:
    if os.environ.get("PYTHONHASHSEED") != "0":
        # SymPy's hash-ordered results (`satisfiable`'s models) follow the
        # string hash seed; the C adapter's fixed order is SymPy's under
        # PYTHONHASHSEED=0, so the expectations are generated under it.
        env = dict(os.environ, PYTHONHASHSEED="0")
        exe = str(PY) if PY.exists() else sys.executable
        sys.exit(subprocess.call([exe, str(ENTRYPOINT), *sys.argv[1:]], env=env))
    try:
        import sympy
        import sympy_bela.sympy as sympy_bela
    except ImportError:
        if not PY.exists():
            sys.exit(f"{PY} not found: run `just setup` first")
        if os.environ.get("BELA_GEN_CAPI_NATIVE_REEXEC"):
            raise
        env = dict(os.environ, BELA_GEN_CAPI_NATIVE_REEXEC="1")
        sys.exit(subprocess.call([str(PY), str(ENTRYPOINT), *sys.argv[1:]], env=env))

    from just.native import _native_cases

    cases = CASES + _native_cases.CASES
    if "--verify" in sys.argv:
        verify(cases, sys.argv[sys.argv.index("--verify") + 1 :])
        return
    body = []
    mismatches = []
    emitted = set()
    for op, args, kwargs in cases:
        want = reference_result(sympy, op, args, kwargs)
        got = call(sympy_bela, op, args, kwargs)
        if got != want:
            mismatches.append(
                f"{op}{tuple(args)}{kwargs}: sympy_bela {got!r} != sympy {want!r}"
            )
        if not c_parsable(args, kwargs) or op in C_FUNCTIONAL or op in C_PYTHON_ONLY:
            continue
        # A repeated case checks nothing new in C. Cases that read or set
        # process state (random streams, error modes) are always emitted:
        # their outcome, or a later case's, depends on the stream's position.
        key = repr((op, args, kwargs))
        if key in emitted and not stateful(op):
            continue
        emitted.add(key)
        cls, text = (None, want) if isinstance(want, str) else want
        c_args = args[1:] if static_receiver(sympy, op, args) else args
        n = len(c_args)
        # One line per case; a failure reports this line (the harness's
        # `run` macro), where the arguments are spelled out.
        parts = []
        if op in SEEDED_POLYNOMIALS:
            parts.extend(
                [
                    "bela_val *seed_args[2] = {NONE(), I(0)};",
                    'const char *seed_names[1] = {"stream"};',
                    f"bela_val *seed_values[1] = {{S({c_string(SEEDED_POLYNOMIALS[op])})}};",
                    'run("_random_seed", seed_args, 2, seed_names, seed_values, 1, NULL, "None");',
                ]
            )
        parts.append(
            f"bela_val *a[{max(n, 1)}] = {{{', '.join(c_value(a) for a in c_args) or 'NULL'}}};"
        )
        if kwargs:
            names = ", ".join(c_string(k) for k in kwargs)
            values = ", ".join(c_value(v) for v in kwargs.values())
            parts.append(f"const char *kn[{len(kwargs)}] = {{{names}}};")
            parts.append(f"bela_val *kv[{len(kwargs)}] = {{{values}}};")
            kw = f"kn, kv, {len(kwargs)}"
        else:
            kw = "NULL, NULL, 0"
        expected_cls = "NULL" if cls is None else c_string(cls)
        parts.append(
            f"run({c_string(op)}, a, {n}, {kw}, {expected_cls}, {c_string(text)});"
        )
        body.append((op, "    { " + " ".join(parts) + " }"))
    if mismatches:
        sys.exit("bela's Python API differs from SymPy:\n" + "\n".join(mismatches))
    outputs = generated_outputs(body)
    write_outputs(outputs, check="--check" in sys.argv)
    if "--check" not in sys.argv:
        print(
            f"wrote {len(outputs)} files: {len(cases)} cases, agreeing with SymPy or exact documented corrections"
        )


def verify(cases, ops) -> None:
    """Check the cases of `ops` (all if empty) against live SymPy."""
    import sympy
    import sympy_bela.sympy as sympy_bela

    chosen = [c for c in cases if not ops or c[0] in ops]
    bad = []
    for op, args, kwargs in chosen:
        want = reference_result(sympy, op, args, kwargs)
        got = call(sympy_bela, op, args, kwargs)
        if got != want:
            bad.append(f"  {op}{tuple(args)}{kwargs}: sympy_bela {got!r} != sympy {want!r}")
    per_op = sorted({c[0] for c in chosen})
    print(
        f"{len(chosen) - len(bad)}/{len(chosen)} cases of {len(per_op)} operations agree with SymPy or exact documented corrections"
    )
    if bad:
        print("\n".join(bad))
        sys.exit(1)
