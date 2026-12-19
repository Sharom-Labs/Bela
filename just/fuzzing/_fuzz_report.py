"""Differential fuzzer, part 6: classify outcomes, sign findings, emit tests."""

from __future__ import annotations

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import re

from just.fuzzing._fuzz_gen import head, source, symbol_source, symbols_used
from just.fuzzing._fuzz_mods import SQ_INDICES, SUBMODULES, sq_symbols
from just.fuzzing._fuzz_mods_ops import MOD_OPS, module_of
from just.fuzzing._fuzz_mods_ops import op_source as mod_op_source

# Most severe first.
SEVERITIES = ["crash", "wrong-result", "wrong-exception", "bela-error", "timeout"]


def classify(ref, got) -> str | None:
    """The finding severity for SymPy outcome ``ref`` and bela outcome ``got``.

    None means no finding: the outcomes agree, or SymPy itself timed out or
    died (then there is nothing to match).
    """
    if ref[0] in ("timeout", "crash", "skipped", "known"):
        return None
    if got[0] == "crash" or got == ["err", "PanicException"]:
        return "crash"
    if got[0] == "timeout":
        return "timeout"
    if ref == got:
        return None
    if ref[0] == "ok" and got[0] == "ok":
        return "wrong-result"
    if ref[0] == "err":
        return "wrong-exception"
    return "bela-error"


def key(case, ref, got) -> tuple:
    """What must stay the same while minimizing (kind of failure, not text)."""
    sev = classify(ref, got)
    detail = ()
    if sev in ("wrong-exception", "bela-error"):
        detail = (
            ref[0],
            ref[1] if ref[0] == "err" else "",
            got[0],
            got[1] if got[0] == "err" else "",
        )
    return (sev, case["op"], *detail)


def _top(text: str) -> str:
    """The outermost constructor of a rendered value (``Add(...)`` -> Add)."""
    t = text.lstrip("'\"[({")
    m = re.match(r"[A-Za-z_][A-Za-z0-9_]*", t)
    return m.group(0) if m else t[:12]


def shape(ref, got) -> str:
    if got[0] == "crash":
        return f"crash rc={got[1]}"
    if got == ["err", "PanicException"]:
        return "panic"
    if got[0] == "timeout":
        return "sympy_bela timeout"
    if ref[0] == "ok" and got[0] == "ok":
        if ref[1][:1] in "'\"" and got[1][:1] in "'\"":
            return "printed text differs"
        return f"{_top(ref[1])} vs {_top(got[1])}"
    a = ref[1] if ref[0] == "err" else "ok"
    b = got[1] if got[0] == "err" else "ok"
    return f"sympy {a} / sympy_bela {b}"


def signature(case, ref, got) -> str:
    return f"{classify(ref, got)}|{case['op']}|{shape(ref, got)}|{head(case['desc'])}"


# -- module attribution ---------------------------------------------------------

_OP_MODULE = {
    "srepr": "core", "str": "printing", "args": "core", "assumptions": "core",
    "eq_rebuild": "core", "free_symbols": "core", "subs": "core",
    "xreplace": "core", "diff": "core", "expand": "core", "evalf": "core",
    "N": "core", "as_real_imag": "core", "simplify": "simplify",
    "trigsimp": "simplify", "powsimp": "simplify", "radsimp": "simplify",
    "factor": "polys", "cancel": "polys", "together": "polys",
    "apart": "polys", "collect": "simplify", "integrate": "integrals",
    "series": "series", "nseries": "series", "limit": "series",
    "solve": "solvers", "solveset": "solvers", "latex": "printing",
    "pretty_unicode": "printing", "pretty_ascii": "printing",
    "simplify_logic": "logic", "to_cnf": "logic", "contains": "sets",
    "set_union": "sets", "set_intersect": "sets", "set_complement": "sets",
    "set_measure": "sets", "set_inf_sup": "sets", "set_boundary": "sets",
    "det": "matrices", "inv": "matrices", "rref": "matrices",
    "eigenvals": "matrices", "charpoly": "matrices", "rank": "matrices",
    "transpose_mul": "matrices", "matrix_pow": "matrices", "poly_div": "polys",
    "poly_gcd": "polys", "factor_list": "polys", "roots": "polys",
    "all_coeffs": "polys", "degree": "polys", "poly_diff": "polys",
    "sqf_list": "polys",
}  # fmt: skip
_KIND_MODULE = {"set": "sets", "matrix": "matrices", "poly": "polys", "bool": "logic"}
_CONSTRUCT_OPS = {"srepr", "args", "eq_rebuild", "free_symbols", "assumptions"}
_FUNC_HEADS = re.compile(r"\bfn:")
_PRINT_OPS = {"srepr", "str", "latex", "pretty_unicode", "pretty_ascii", "expand"}


def module(case, ref, got) -> str:
    """The probable owning module (a triage hint, refined by hand)."""
    op = case["op"]
    if case["kind"] in ("table", "table-c"):
        from just.fuzzing._fuzz_table_run import module as table_module

        return table_module(case)
    if op in MOD_OPS:
        return module_of(op)
    if case["kind"] in SUBMODULES and op in _PRINT_OPS:
        return case["kind"]
    if op in _CONSTRUCT_OPS or op == "str":
        if op == "str":
            return "printing"
        if case["kind"] in _KIND_MODULE:
            return _KIND_MODULE[case["kind"]]
        if "fn" in _heads(case["desc"]) and op != "assumptions":
            return "functions"
        return "core"
    return _OP_MODULE.get(op, "core")


def _heads(d, out=None):
    out = set() if out is None else out
    if isinstance(d, list) and d and isinstance(d[0], str):
        out.add(d[0])
        for a in d[1:]:
            _heads(a, out)
    elif isinstance(d, list):
        for a in d:
            _heads(a, out)
    return out


# -- regression tests -------------------------------------------------------------


def op_source(case, ref=None, got=None) -> str:
    """Python source for the case's operation, with E the built object."""
    from just.fuzzing._fuzz_ops import ASSUMPTIONS

    op, arg, e = case["op"], case["arg"], "E"
    if case["kind"] in ("table", "table-c"):
        from just.fuzzing._fuzz_table import call_source as table_source

        return table_source(case["desc"])
    if op in MOD_OPS:
        return mod_op_source(case)
    simple = {
        "srepr": f"srepr({e})", "str": f"str({e})", "free_symbols": f"sorted(map(srepr, {e}.free_symbols))",
        "args": f"({e}.func.__name__, {e}.args)", "integrate": f"integrate({e}, x)",
        "nseries": f"{e}.nseries(x, 0, 3)", "solve": f"solve({e}, x)",
        "solveset": f"solveset({e}, x)", "latex": f"latex({e})",
        "pretty_unicode": f"pretty({e}, use_unicode=True)",
        "pretty_ascii": f"pretty({e}, use_unicode=False)",
        "as_real_imag": f"{e}.as_real_imag()", "apart": f"apart({e}, x)",
        "collect": f"collect(expand({e}), x)", "set_measure": f"{e}.measure",
        "set_inf_sup": f"({e}.inf, {e}.sup)", "set_boundary": f"{e}.boundary",
        "det": f"{e}.det()", "inv": f"{e}.inv()", "rref": f"{e}.rref()",
        "eigenvals": f"sorted({e}.eigenvals().items(), key=str)",
        "charpoly": f"{e}.charpoly(Symbol('lamda')).as_expr()",
        "rank": f"{e}.rank()", "transpose_mul": f"{e}.T*{e}",
        "factor_list": f"{e}.factor_list()", "roots": f"sorted(roots({e}).items(), key=str)",
        "degree": f"{e}.degree()", "poly_diff": f"{e}.diff(x)", "sqf_list": f"{e}.sqf_list()",
        "all_coeffs": f"{e}.all_coeffs()" if len(case["desc"]) == 3 else f"{e}.coeffs()",
        "eq_rebuild": f"({e} == {e}.func(*{e}.args), {e}.func(*{e}.args) == {e})",
    }  # fmt: skip
    if op in simple:
        return simple[op]
    if op in (
        "expand",
        "simplify",
        "factor",
        "cancel",
        "together",
        "trigsimp",
        "powsimp",
        "radsimp",
        "simplify_logic",
        "to_cnf",
    ):
        return f"{op}({e})"
    if op == "assumptions":
        names = ASSUMPTIONS
        if ref and got and ref[0] == got[0] == "ok":
            a, b = _split_list(ref[1]), _split_list(got[1])
            if len(a) == len(b) == len(ASSUMPTIONS):
                names = [
                    n for n, u, v in zip(ASSUMPTIONS, a, b) if u != v
                ] or ASSUMPTIONS
        names = [n for n in names if n != "is_polynomial_x"] or ["is_number"]
        return "(" + ", ".join(f"{e}.{n}" for n in names) + ",)"
    if op in ("subs", "xreplace"):
        old, new = source(arg[0]), source(arg[1])
        return (
            f"{e}.subs({old}, {new})"
            if op == "subs"
            else f"{e}.xreplace({{{old}: {new}}})"
        )
    if op == "diff":
        return f"diff({e}, {arg})"
    if op == "series":
        return f"series({e}, x, {arg[0]}, {arg[1]})"
    if op == "limit":
        d = arg[1] if arg[0] in "01" else "+"
        return f"limit({e}, x, {arg[0]}, {d!r})"
    if op == "evalf":
        return f"{e}.evalf({arg})"
    if op == "N":
        return f"N({e}, {arg})"
    if op == "contains":
        return f"{e}.contains({source(arg)})"
    if op == "set_union":
        return f"{e}.union({source(arg)})"
    if op == "set_intersect":
        return f"{e}.intersect({source(arg)})"
    if op == "set_complement":
        return f"Complement({e}, {source(arg)})"
    if op == "matrix_pow":
        return f"{e}**{arg}"
    if op == "poly_div":
        return f"div({e}, {source(arg)})"
    if op == "poly_gcd":
        return f"gcd({e}, {source(arg)})"
    raise ValueError(op)


def _split_list(text):
    return [s.strip() for s in text.strip("[]").split(",")]


def regression_test(case, ref, got, name: str) -> str:
    """A ready-to-paste SymPy-comparison test in the style of tests/py."""
    if case["kind"] in ("table", "table-c"):
        return _table_regression_test(case, ref, got, name)
    syms = symbols_used(case["desc"], case.get("arg"))
    if case["op"] in ("diff",) and case["arg"] not in syms:
        syms.append(case["arg"])
    kind = case["kind"]
    extra = ["t", "s"] if kind in ("laplace", "ilaplace", "mellin", "fourier") else []
    if kind in ("fourier", "stats", "intpoly"):
        extra += ["y", "z"]
    for s in (*extra, "x"):
        if s not in syms:
            syms.append(s)
    names = sorted(set(syms))
    decls = "\n".join(f"        {symbol_source(s)}" for s in names)
    if kind == "fourier":  # the transform variable (a plain Symbol)
        decls += '\n        k = M.Symbol("k")'
        names += ["k"]
    if kind == "secondquant":
        for s in sq_symbols(case["desc"]):
            kw = f", {SQ_INDICES[s]}=True" if SQ_INDICES[s] else ""
            decls += f'\n        {s} = M.Symbol("{s}"{kw})'
            names.append(s)
    subs = SUBMODULES.get(kind, [])
    imports = ""
    if subs:
        imports = (
            f"        for path in {subs!r}:\n"
            '            sm = importlib.import_module(M.__name__ + "." + path)\n'
            "            ns.update({k: getattr(sm, k) for k in dir(sm) "
            'if not k.startswith("_")})\n'
        )
    expr_src = source(case["desc"])
    if kind == "beam":
        build = f"exec({expr_src!r}, ns)"
    else:
        build = f'ns["E"] = eval({expr_src!r}, ns)'
    op_src = op_source(case, ref, got)
    sev = classify(ref, got)
    ret = "v if isinstance(v, str) else M.srepr(v)"
    if "Dummy(" in "".join(str(o) for o in (ref, got)):
        ret = f're.sub(r"dummy_index=-?\\d+", "", {ret})  # needs `import re`'
    note = ""
    if sev in ("crash", "timeout"):
        note = (
            "    # bela crashes or hangs here: guard it in a subprocess like\n"
            "    # tests/py/fuzz/core/test_robustness.py before adding it to a suite.\n"
        )
    if subs:
        note += "    # needs `import importlib`\n"
    return f'''def test_{name}():
    """{sev}: SymPy {_brief(ref)}, bela {_brief(got)}."""
{note}
    def run(M):
        ns = {{k: getattr(M, k) for k in dir(M) if not k.startswith("_")}}
{imports}{decls}
        ns.update({", ".join(f"{s}={s}" for s in names)})
        try:
            {build}
            v = eval({op_src!r}, ns)
        except Exception as e:  # noqa: BLE001
            return f"ERR {{type(e).__name__}}"
        return {ret}

    assert run(sympy_bela) == run(sympy)
'''


def _brief(out) -> str:
    if out[0] == "ok":
        t = out[1].replace("\\", "/").replace("\n", " ").replace('"', "'")
        return "gives " + (t if len(t) <= 60 else t[:57] + "...")
    if out[0] == "err":
        return f"raises {out[1]}"
    if out[0] == "crash":
        return f"crashes (rc={out[1]})"
    return out[0]


def _table_regression_test(case, ref, got, name: str) -> str:
    """A table case through the catalog runner (``gen_capi_native_tests.call``),
    the same public call each library makes in the fuzzer."""
    from just.fuzzing._fuzz_table import call_source, decode_case, exact_source, py_repr

    sev = classify(ref, got)
    if case["kind"] == "table-c":
        op, a, kw = decode_case(case["desc"])
        args = f"{op!r}, {py_repr(a)}, {py_repr(kw)})"
        return f'''def test_{name}():
    """{sev}: the Python and C adapters differ on {call_source(case["desc"])[:70]}."""
    # needs just/ on sys.path; see just/native/native_parity.py
    import _native_case_types
    from just.native.native_parity import case_outcomes

    py, c = eval({("case_outcomes(" + args)!r}, {{**vars(_native_case_types), "case_outcomes": case_outcomes}})
    assert py == c
'''
    return f'''def test_{name}():
    """{sev}: SymPy {_brief(ref)}, bela {_brief(got)}."""
    # {call_source(case["desc"])}
    # needs just/ on sys.path (the catalog runner of just/capi/gen_capi_native_tests.py)
    import _native_case_types
    from just.capi.gen_capi_native_tests import call

    def run(M):
        ns = {{**vars(_native_case_types), "call": call, "M": M}}
        return eval({exact_source(case["desc"])!r}, ns)

    assert run(sympy_bela) == run(sympy)
'''
