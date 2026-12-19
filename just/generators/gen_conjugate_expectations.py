# /// script
# requires-python = ">=3.12"
# ///
"""Freeze reference-only conjugation expectations; never invoked by tests/builds."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))



import argparse
import ast
import hashlib
import json
import os
import subprocess
from contextlib import contextmanager
from importlib import import_module, util

ROOT = Path(__file__).resolve().parents[2]
if os.environ.get("PYTHONHASHSEED") != "0":
    raise SystemExit(
        subprocess.call(
            [sys.executable, *sys.argv], env={**os.environ, "PYTHONHASHSEED": "0"}
        )
    )
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--upstream", type=Path, required=True)
parser.add_argument("--output", type=Path, required=True)
args = parser.parse_args()
sys.path[:0] = [str(ROOT / "tests/py/support"), str(ROOT / "just"), str(ROOT / "bench")]
import sympy
from sympy_suite import param_cases

# Reuse only the source-pinned method descriptors, not a generator's execution.
tree = ast.parse((ROOT / "just/generators/gen_mod_codegen_expectations.py").read_text(encoding="utf-8"))
node = next(
    n
    for n in tree.body
    if isinstance(n, ast.Assign)
    and any(isinstance(t, ast.Name) and t.id == "SOURCES" for t in n.targets)
)
sources = ast.literal_eval(node.value)
# The conjugation methods of the master adoption: the scalar protocol and
# NumPy's (and so CuPy's and JAX's) array function.
CONJUGATE = [
    ("pycode", "AbstractPythonCodePrinter", "_print_conjugate", sources[1][3]),
    (
        "numpy",
        "NumPyPrinter",
        "_print_conjugate",
        "a118d8efb8c20f4cd7b5a3f735a3c454c5b745a3b28f44eef8f8e2cfa4ac0d92",
    ),
]
sources.extend(CONJUGATE)
patches, provenance = [], []
for module, clsname, method, digest in sources:
    path = args.upstream / "printing" / f"{module}.py"
    text = path.read_text(encoding="utf-8")
    assert hashlib.sha256(text.encode()).hexdigest() == digest, path
    cls = getattr(import_module("sympy.printing." + module), clsname)
    cn = next(
        n
        for n in ast.parse(text).body
        if isinstance(n, ast.ClassDef) and n.name == clsname
    )
    fn = next(n for n in cn.body if isinstance(n, ast.FunctionDef) and n.name == method)
    old = cls.__dict__.get(method)
    globals_ = dict((old or cls._print_Mod).__globals__)
    exec(compile(ast.Module(body=[fn], type_ignores=[]), str(path), "exec"), globals_)  # noqa: S102
    patches.append((cls, method, old, globals_[method]))
    provenance.append(
        {
            "file": str(path.relative_to(args.upstream)),
            "sha256": digest,
            "method": clsname + "." + method,
        }
    )


@contextmanager
def corrected(conjugate):
    chosen = patches if conjugate else patches[: -len(CONJUGATE)]
    from sympy.printing.tensorflow import TensorflowPrinter

    try:
        for cls, name, _, fn in chosen:
            setattr(cls, name, fn)
        # Preserve the existing TensorFlow function dispatcher. TensorFlow
        # tensors do not support the generic scalar .conjugate() protocol.
        if conjugate:
            TensorflowPrinter._print_conjugate = TensorflowPrinter._print_Function
        yield
    finally:
        if conjugate:
            del TensorflowPrinter._print_conjugate
        for cls, name, old, _ in reversed(chosen):
            if old is None:
                delattr(cls, name)
            else:
                setattr(cls, name, old)


spec = util.spec_from_file_location(
    "reference_conjugate_cases", ROOT / "tests/py/utilities/test_lambdify.py"
)
m = util.module_from_spec(spec)
spec.loader.exec_module(m)
records = {}


def observe(case, compute):
    with corrected(False):
        before = compute()
    with corrected(True):
        after = compute()
    if before != after:
        key = repr(case)
        record = {"before": repr(before), "after": repr(after)}
        assert key not in records or records[key] == record
        records[key] = record


for source in [*m.EXPRS, *m.NESTED]:
    for printer in m.PRINTERS:
        observe(
            ("printer", source, printer),
            lambda source=source, printer=printer: m.printed(sympy, source, printer),
        )
for name in [
    "test_printers_random",
    "test_printers_random_complex_parts",
    "test_printers_random_diff",
    "test_printers_random_minmax",
]:
    for case in param_cases(getattr(m, name)):
        prog = case["args"]["prog"]
        try:
            expr = m.build(prog, sympy)
        except ValueError:
            continue
        for printer in m.FUZZ_PRINTERS:
            observe(
                ("fuzz", prog, printer),
                lambda expr=expr, printer=printer: m.fuzz_printed(sympy, expr, printer),
            )
for arguments, source, modules, kw, points in m.LAMBDIFY:
    observe(
        ("lambdify", arguments, source, repr(modules), repr(kw)),
        lambda arguments=arguments, source=source, modules=modules, kw=kw, points=points: (
            m.lambdify_result(sympy, arguments, source, modules, kw, points)
        ),
    )
for prog, modules in m.lambdify_cases(24, 150):
    expr = m.build(prog, sympy)
    observe(
        ("random_lambdify", prog, modules),
        lambda expr=expr, modules=modules: m.random_lambdify_result(
            sympy, expr, modules
        ),
    )
# Preserve the exact existing call helper, including its exception protocol.
tree = ast.parse((ROOT / "tests/py/utilities/test_lambdify.py").read_text(encoding="utf-8"))
outer = next(
    n
    for n in tree.body
    if isinstance(n, ast.FunctionDef) and n.name == "test_printer_calls"
)
inner = next(n for n in outer.body if isinstance(n, ast.FunctionDef))
for case in param_cases(m.test_printer_calls):
    source = case["args"]["src"]
    namespace = dict(vars(m), src=source)
    exec(  # noqa: S102 - unchanged original reference-only helper
        compile(
            ast.Module(body=[inner], type_ignores=[]),
            "original-reference-call-helper",
            "exec",
        ),
        namespace,
    )
    observe(("printer_call", source), lambda run=namespace["run"]: run(sympy))
args.output.write_text(
    json.dumps(
        {
            "upstream": "33ba4758383a77c8a49a97f01ba08d7184fb59db",
            "provenance": provenance,
            "lambdify": records,
        },
        indent=2,
    )
    + "\n",
    encoding="utf-8", newline="\n",
)
print(len(records), "reference-only replacements")
