# /// script
# requires-python = ">=3.12"
# dependencies = ["sympy==1.14.0", "pytest>=8"]
# ///
"""Freeze reference-only Rust cast/grouping corrections; never used by tests.

Install hash-verified unmodified master TypeCast.__init__ and the previously
adopted CodePrinter._print_Mul in the 1.14 oracle, temporarily. Two small
additional reference methods implement complete integer cast operands and
Rust's required parentheses before '<'. No bela output supplies a value.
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
from types import FunctionType

ROOT = Path(__file__).resolve().parents[2]
if os.environ.get("PYTHONHASHSEED") != "0":
    raise SystemExit(
        subprocess.call(
            [sys.executable, *sys.argv], env={**os.environ, "PYTHONHASHSEED": "0"}
        )
    )
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--upstream", type=Path, required=True)
parser.add_argument("--check", action="store_true")
args = parser.parse_args()
sys.path[:0] = [str(ROOT / "tests/py/support"), str(ROOT / "just"), str(ROOT / "bench")]
import code_printer_adoptions as adoptions
import sympy
from sympy.core.cache import clear_cache
from sympy.printing import rust
from sympy.printing.precedence import PRECEDENCE, precedence
from sympy_suite import param_cases

# Build the previous reviewed baseline, not this generator's own replacements.
adoptions.RUST_CAST_DATA = {"code": {}, "rust": {}}
patches, provenance = [], []
for module, clsname, method, digest in [
    (
        "rust",
        "TypeCast",
        "__init__",
        "a1b3c91335dfda114d92969eace43372381c4d6c411e344b8aad500ef4edb363",
    ),
    (
        "codeprinter",
        "CodePrinter",
        "_print_Mul",
        "6b6c760d4794b89075314caabdac4d3a3ae3e5801c7ba2caf17b2674d415b24b",
    ),
]:
    source = args.upstream / "printing" / f"{module}.py"
    text = source.read_text(encoding="utf-8")
    assert hashlib.sha256(text.encode()).hexdigest() == digest, source
    tree = ast.parse(text)
    clsnode = next(
        n for n in tree.body if isinstance(n, ast.ClassDef) and n.name == clsname
    )
    node = next(
        n for n in clsnode.body if isinstance(n, ast.FunctionDef) and n.name == method
    )
    cls = getattr(import_module("sympy.printing." + module), clsname)
    namespace = dict(
        getattr(cls, method).__globals__, PRECEDENCE=PRECEDENCE, precedence=precedence
    )
    holder = ast.ClassDef(
        name="_ReviewedMethod",
        bases=[],
        keywords=[],
        body=[node],
        decorator_list=[],
        type_params=[],
    )
    module_ast = ast.fix_missing_locations(ast.Module([holder], []))
    exec(compile(module_ast, str(source), "exec"), namespace)  # noqa: S102 - hash-verified upstream source, offline only
    extracted = namespace["_ReviewedMethod"].__dict__[method]
    assert extracted.__code__.co_freevars in [(), ("__class__",)]

    # Preserve zero-argument super() with the actual target class, not the
    # temporary extraction container; the upstream method body is unchanged.
    def class_cell(value):
        return (lambda: value).__closure__[0]

    closure = (class_cell(cls),) if extracted.__code__.co_freevars else None
    installed = FunctionType(
        extracted.__code__, namespace, method, extracted.__defaults__, closure
    )
    patches.append((cls, method, installed))
    provenance.append(
        {"module": module, "class": clsname, "method": method, "source_sha256": digest}
    )


def print_cast(self, expr):
    if not expr.explicit:
        return self._print(expr.expr)
    # Protect a complete arithmetic operand, not only its last factor/term.
    return (
        self.parenthesize(expr.expr, PRECEDENCE["Mul"] + 1)
        + " as "
        + self.type_mappings[self.type_aliases[expr.type_]]
    )


original_relational = rust.RustCodePrinter._print_Relational


def print_relational(self, expr):
    if expr.lhs.is_integer and not expr.rhs.is_integer and expr.rel_op == "<":
        lhs = self._cast_to_float(expr.lhs)
        left = self._print(lhs)
        if isinstance(lhs, rust.TypeCast) and lhs.explicit:
            left = f"({left})"
        return left + " < " + self._print(self._cast_to_float(expr.rhs))
    return original_relational(self, expr)


patches += [
    (rust.RustCodePrinter, "_print_TypeCast", print_cast),
    (rust.RustCodePrinter, "_print_Relational", print_relational),
]


@contextmanager
def corrected():
    saved = [(cls, name, getattr(cls, name)) for cls, name, _ in patches]
    callbacks = adoptions.expected_code, adoptions.expected_rust
    try:
        for cls, name, method in patches:
            setattr(cls, name, method)
        # Mul caching can otherwise reuse wrappers created under the old
        # constructor, whose per-instance precedence is still atomic.
        clear_cache()
        adoptions.expected_code = lambda expression, printer, settings, value: value
        adoptions.expected_rust = lambda case, value: value
        yield
    finally:
        for cls, name, method in saved:
            setattr(cls, name, method)
        clear_cache()
        adoptions.expected_code, adoptions.expected_rust = callbacks


def load(path, name):
    spec = util.spec_from_file_location(name, ROOT / path)
    module = util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


module = load("tests/py/printing/test_code_printers.py", "rust_cast_reference_cases")
records, counts = {}, {}


def observe(expr, **kw):
    before = module.printed(sympy, expr, "rust", **kw)
    with corrected():
        after = module.printed(sympy, expr, "rust", **kw)
    if before != after:
        assert not (isinstance(after, tuple) and after[:1] == ("error",)), after
        key = repr(
            (sympy.srepr(expr), "rust", sorted((k, str(v)) for k, v in kw.items()))
        )
        record = {"before": repr(before), "after": repr(after)}
        assert key not in records or records[key] == record
        records[key] = record


for name in [
    "test_printer",
    "test_printer_settings",
    "test_matrices",
    "test_printers_random",
    "test_printers_random_complex_parts",
    "test_printers_random_minmax",
]:
    count = 0
    for case in param_cases(getattr(module, name)):
        values = case["args"]
        if "prog" not in values and values["printer"] != "rust":
            continue
        try:
            expr = (
                module.build(values["prog"], sympy)
                if "prog" in values
                else module.evaluated(sympy, values["src"])
            )
        except Exception as error:  # noqa: BLE001 - log unbuildable reference descriptors
            print(
                f"Unbuildable reference {name}: {values!r}: {error!r}", file=sys.stderr
            )
            continue
        observe(expr, **module.VARIANTS.get(values.get("variant"), {}))
        if name == "test_matrices":
            matrix = sympy.MatrixSymbol("A", *expr.shape)
            observe(expr, assign_to=matrix)
            observe(matrix[0, 0] + matrix[expr.shape[0] - 1, expr.shape[1] - 1])
        count += 1
    counts[name] = count
rust_module = load("tests/py/printing/test_rust_code.py", "rust_cast_specific_cases")
rust_records = {}
for case in rust_module._cases(sympy):
    before = rust_module._run(sympy, case)
    with corrected():
        after = rust_module._run(sympy, case)
    if before != after:
        rust_records[case] = {"before": repr(before), "after": repr(after)}
result = (
    json.dumps(
        {
            "upstream": "33ba4758383a77c8a49a97f01ba08d7184fb59db",
            "generator_sha256": hashlib.sha256(
                (Path(__file__).resolve().parents[2] / 'just/generators/gen_rust_cast_expectations.py').read_text(encoding="utf-8").encode()
            ).hexdigest(),
            "provenance": provenance,
            "additional_corrections": "Complete integer cast operands and left-cast parentheses before Rust '<'; certified by compiled Rust values.",
            "cases_executed": counts,
            "code": records,
            "rust": rust_records,
        },
        indent=2,
    )
    + "\n"
)
output = ROOT / "tests/py/printing/data/rust_cast_expectations.json"
if args.check:
    assert output.read_text(encoding="utf-8") == result, (
        "Frozen Rust cast expectations differ"
    )
else:
    output.write_text(result, encoding="utf-8")
print(
    f"Verified {len(records)} code and {len(rust_records)} Rust-specific replacements"
)
