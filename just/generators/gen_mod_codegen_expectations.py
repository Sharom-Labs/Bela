# /// script
# requires-python = ">=3.12"
# ///
"""Freeze reference-only #30428 expectations; never used by builds or tests.

Use the project interpreter and a local checkout of pinned SymPy master. Only
three unmodified upstream printer methods are installed in the SymPy 1.14
oracle, temporarily, to isolate this PR from unrelated master changes. No
bela output is used to manufacture an expectation. Normal tests load the
frozen data, check old reference values literally, and never patch SymPy.
"""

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
parser.add_argument(
    "--upstream",
    type=Path,
    required=True,
    help="Pinned upstream sympy package directory",
)
parser.add_argument(
    "--output",
    type=Path,
    default=ROOT / "tests/py/printing/data/mod_codegen_master_expectations.json",
)
parser.add_argument("--check", action="store_true")
args = parser.parse_args()
sys.path[:0] = [str(ROOT / "tests/py/support"), str(ROOT / "just"), str(ROOT / "bench")]
import sympy
from sympy.printing.precedence import PRECEDENCE
from sympy_suite import param_cases

SOURCES = [
    (
        "codeprinter",
        "CodePrinter",
        "_print_Mul",
        "6b6c760d4794b89075314caabdac4d3a3ae3e5801c7ba2caf17b2674d415b24b",
    ),
    (
        "pycode",
        "AbstractPythonCodePrinter",
        "_print_Mod",
        "452158dc4ee7195fd5971f4331bf9032054e69c9f7873e1721e079b0a1e5027e",
    ),
    (
        "jscode",
        "JavascriptCodePrinter",
        "_print_Mod",
        "26d6ffd95913dbd95285e3fcf827d224d9f5598a2330b2a8cc07b51aaaed7470",
    ),
]
patches, provenance = [], []
for module_name, class_name, method, expected_hash in SOURCES:
    cls = getattr(import_module("sympy.printing." + module_name), class_name)
    path = args.upstream / "printing" / f"{module_name}.py"
    text = path.read_text(encoding="utf-8")
    digest = hashlib.sha256(text.encode()).hexdigest()
    if digest != expected_hash:
        raise ValueError(f"Unreviewed upstream source: {path}")
    tree = ast.parse(text)
    class_node = next(
        n for n in tree.body if isinstance(n, ast.ClassDef) and n.name == class_name
    )
    node = next(
        n
        for n in class_node.body
        if isinstance(n, ast.FunctionDef) and n.name == method
    )
    original = getattr(cls, method)
    namespace = dict(original.__globals__, PRECEDENCE=PRECEDENCE)
    exec(  # noqa: S102 - exact upstream source hash is checked above
        compile(ast.Module(body=[node], type_ignores=[]), str(path), "exec"), namespace
    )
    patches.append((cls, method, original, namespace[method]))
    provenance.append(
        {
            "file": f"printing/{module_name}.py",
            "sha256": digest,
            "method": class_name + "." + method,
        }
    )


@contextmanager
def corrected():
    try:
        for cls, name, _, new in patches:
            setattr(cls, name, new)
        yield
    finally:
        for cls, name, old, _ in patches:
            setattr(cls, name, old)


def load(path, name):
    spec = util.spec_from_file_location(name, ROOT / path)
    module = util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# Regeneration must not consume the existing replacement table.
import code_printer_adoptions

code_printer_adoptions.expected_code = lambda expression, printer, settings, value: (
    value
)
code_printer_adoptions.expected_rust = lambda case, value: value
code_printer_adoptions.expected_biomechanics = lambda case, value: value
code_printer_adoptions.expected_lambdify = lambda case, value: value
m = load("tests/py/printing/test_code_printers.py", "printer_reference_cases")
raw_printed, records = m.printed, {}


def observe(expr, printer, **kw):
    before = raw_printed(sympy, expr, printer, **kw)
    with corrected():
        after = raw_printed(sympy, expr, printer, **kw)
    if before != after:
        key = repr(
            (sympy.srepr(expr), printer, sorted((k, str(v)) for k, v in kw.items()))
        )
        record = {"before": repr(before), "after": repr(after)}
        if key in records and records[key] != record:
            raise ValueError(f"Nondeterministic reference: {key}")
        records[key] = record


counts = {}
for name in (
    "test_printer",
    "test_printer_settings",
    "test_matrices",
    "test_printers_random",
    "test_printers_random_complex_parts",
    "test_printers_random_minmax",
):
    count = 0
    for case in param_cases(getattr(m, name)):
        values = case["args"]
        if "prog" in values:
            try:
                expr = m.build(values["prog"], sympy)
            except Exception as error:  # noqa: BLE001 - log unbuildable references
                print(
                    f"Unbuildable reference {name}: {values!r}: {error!r}",
                    file=sys.stderr,
                )
                continue
            for printer in m.PRINTERS:
                observe(expr, printer)
        else:
            try:
                expr = m.evaluated(sympy, values["src"])
            except Exception as error:  # noqa: BLE001 - log unbuildable references
                print(
                    f"Unbuildable reference {name}: {values!r}: {error!r}",
                    file=sys.stderr,
                )
                continue
            printer = values["printer"]
            if name == "test_matrices":
                observe(expr, printer)
                matrix = sympy.MatrixSymbol("A", *expr.shape)
                observe(expr, printer, assign_to=matrix)
                observe(
                    matrix[0, 0] + matrix[expr.shape[0] - 1, expr.shape[1] - 1], printer
                )
            else:
                observe(expr, printer, **m.VARIANTS.get(values.get("variant"), {}))
        count += 1
    counts[name] = count
    print(name, count, flush=True)

bio = load(
    "tests/py/physics/biomechanics/test_biomechanics_curves.py",
    "biomechanics_reference_cases",
)
biomechanics = {}
for name in bio.CURVES:
    before = bio.describe_safe(sympy, name)
    with corrected():
        after = bio.describe_safe(sympy, name)
    if before != after:
        biomechanics[name] = {"before": before, "after": after}
rust_module = load("tests/py/printing/test_rust_code.py", "rust_reference_cases")
rust_records = {}
for name in rust_module._cases(sympy):
    before = rust_module._run(sympy, name)
    with corrected():
        after = rust_module._run(sympy, name)
    if before != after:
        rust_records[name] = {"before": repr(before), "after": repr(after)}
lambda_module = load("tests/py/utilities/test_lambdify.py", "lambdify_reference_cases")
lambda_records, retained_lambda_exceptions = {}, {}


def observe_lambda(case, compute):
    before = compute()
    with corrected():
        after = compute()
    if before != after:
        key = repr(case)
        record = {"before": repr(before), "after": repr(after)}
        # #30428 adopts valid generated code, not incidental changes between
        # two failing printers. Keep exact 1.14 exceptions in runtime tests,
        # and record both source-derived failures for review instead.
        if (
            isinstance(before, tuple)
            and isinstance(after, tuple)
            and before[:1] == after[:1] == ("error",)
        ):
            retained_lambda_exceptions[key] = record
            return
        if key in lambda_records and lambda_records[key] != record:
            raise ValueError(f"Nondeterministic lambdify reference: {key}")
        lambda_records[key] = record


for src in [*lambda_module.EXPRS, *lambda_module.NESTED]:
    for printer in lambda_module.PRINTERS:
        observe_lambda(
            ("printer", src, printer),
            lambda src=src, printer=printer: lambda_module.printed(sympy, src, printer),
        )
for name in (
    "test_printers_random",
    "test_printers_random_complex_parts",
    "test_printers_random_diff",
    "test_printers_random_minmax",
):
    for case in param_cases(getattr(lambda_module, name)):
        prog = case["args"]["prog"]
        try:
            expr = lambda_module.build(prog, sympy)
        except ValueError:
            continue
        for printer in lambda_module.FUZZ_PRINTERS:
            observe_lambda(
                ("fuzz", prog, printer),
                lambda expr=expr, printer=printer: lambda_module.fuzz_printed(
                    sympy, expr, printer
                ),
            )
for arguments, src, modules, kw, points in lambda_module.LAMBDIFY:
    observe_lambda(
        ("lambdify", arguments, src, repr(modules), repr(kw)),
        lambda arguments=arguments, src=src, modules=modules, kw=kw, points=points: (
            lambda_module.lambdify_result(sympy, arguments, src, modules, kw, points)
        ),
    )
for prog, modules in lambda_module.lambdify_cases(24, 150):
    expr = lambda_module.build(prog, sympy)
    observe_lambda(
        ("random_lambdify", prog, modules),
        lambda expr=expr, modules=modules: lambda_module.random_lambdify_result(
            sympy, expr, modules
        ),
    )
result = (
    json.dumps(
        {
            "upstream": "33ba4758383a77c8a49a97f01ba08d7184fb59db",
            "pr": "SymPy PR 30428",
            "provenance": provenance,
            "cases_executed": counts,
            "code": records,
            "rust": rust_records,
            "biomechanics": biomechanics,
            "lambdify": lambda_records,
            "retained_lambdify_exceptions": retained_lambda_exceptions,
        },
        indent=2,
    )
    + "\n"
)
if args.check:
    if args.output.read_text(encoding="utf-8") != result:
        raise SystemExit("Frozen reference table differs")
else:
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(result, encoding="utf-8")
print(
    f"Verified {len(records)} printer, {len(rust_records)} Rust, "
    f"{len(biomechanics)} biomechanics and {len(lambda_records)} lambdify replacements"
)
