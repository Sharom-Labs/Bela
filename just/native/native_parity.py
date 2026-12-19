# /// script
# requires-python = ">=3.12"
# ///
"""Parity between the two adapters of the shared native API over every
operation: each verifier case (``just/native/_native_cases.py`` and the C test
generator's core list) runs through the Python adapter (bela's Python
API) and as the C adapter runs it (``_native_call_as_c``: the arguments
as C values, the native host, C's error class and message); the outcomes
must be identical.

    uv run just/native/native_parity.py [OP...]   # compare (the cases of OPs)
    uv run just/native/native_parity.py --write-known

The differences that remain are listed in
``tests/py/parity/native/native_parity_known.txt`` (a burn-down list: fix one,
remove its line). The sweep is a tool, not a test contract; its fixture
helpers are tested in ``tests/py/tooling/native/test_native_parity_fixtures.py``.
Printing over SymPy's docstring values is ``just/coverage/print_parity.py``.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import argparse

ROOT = Path(__file__).resolve().parents[2]
KNOWN = ROOT / "tests/py/parity/native/native_parity_known.txt"


def unsupported_in_c(c: str) -> bool:
    """C reports the call unsupported natively (a capability gap, not a
    difference)."""
    return c.startswith("err:NotImplementedError: ") and (
        "native API" in c or "C API" in c or "needs Python" in c
    )


def _sorted_repr(r) -> str:
    """`repr(r)` with every set's items sorted by text, as C prints them."""
    if isinstance(r, frozenset):
        items = ", ".join(sorted(_sorted_repr(x) for x in r))
        return "frozenset({" + items + "})" if r else "frozenset()"
    if isinstance(r, set):
        return (
            "{" + ", ".join(sorted(_sorted_repr(x) for x in r)) + "}" if r else "set()"
        )
    if isinstance(r, list):
        return "[" + ", ".join(_sorted_repr(x) for x in r) + "]"
    if isinstance(r, tuple):
        if len(r) == 1:
            return f"({_sorted_repr(r[0])},)"
        return "(" + ", ".join(_sorted_repr(x) for x in r) + ")"
    return repr(r)


def _case_result(r, operation=None) -> str:
    from just.native._native_observe import project_result

    r = project_result(operation, r)
    if operation == "_dict_reorder":
        # This helper returns two lazy iterables (map/generator and a values
        # view). Compare their actual ordered contents, not carrier reprs.
        monomials, coefficients = r
        r = (list(monomials), list(coefficients))
    if type(r).__name__ == "Subset":
        return f"Subset({r.subset}, {r.superset})"
    if type(r).__name__ == "GrayCode":
        return f"GrayCode({r.n}, current={r.current})"
    if isinstance(r, frozenset):
        return _sorted_repr(r)
    if isinstance(r, (list, tuple)) and any(isinstance(x, (set, frozenset)) for x in r):
        return _sorted_repr(r)
    if isinstance(r, set):
        return _sorted_repr(r)
    from just.native._native_observe import (
        default_object_repr,
        default_reprs_in_sequence,
    )

    observed = default_object_repr(r)
    if observed is None:
        observed = default_reprs_in_sequence(r)
    return str(r) if observed is None else observed


def c_arg(g, sympy_bela, a):
    """The Python value of the argument C passes: an explicit matrix `M` is
    C's immutable matrix value (`M(...)`); only `MM` is a shared mutable
    handle, as the bridge represents a Python mutable matrix."""
    return _as_c_matrices(g, a, g.sympy_arg(sympy_bela, a))


def _as_c_matrices(g, a, v):
    if isinstance(a, (g.MM, g.SM)):
        return v
    if isinstance(a, g.M):
        return v.as_immutable()
    if isinstance(a, dict) and isinstance(v, dict):
        return {
            _as_c_matrices(g, k, vk): _as_c_matrices(g, x, vx)
            for (k, x), (vk, vx) in zip(a.items(), v.items(), strict=True)
        }
    if isinstance(a, (list, tuple)) and type(v) is type(a) and len(v) == len(a):
        return type(a)(_as_c_matrices(g, x, y) for x, y in zip(a, v, strict=True))
    return v


def _has_object_fixture(g, value):
    if isinstance(value, g.X) and isinstance(value.dom, (g.AD, g.OF, g.DP)):
        # A DMF's Python snapshot cannot supply C's native polynomial domain.
        return True
    if isinstance(value, (g.OB, g.DMX)):
        return True
    if isinstance(value, g.RO) and value.class_name == "types.SimpleNamespace":
        # These are owned C records, not Python objects to snapshot back.
        return True
    if isinstance(value, g.ST):
        # Array-expression children carry typed array snapshots in C; publishing
        # the intermediate through Python replaces them by host-only wrappers.
        return (
            value.name.startswith("tensor.array.expressions.")
            or value.name in {"_obj_new", "_obj_construct"}
            or any(_has_object_fixture(g, arg) for arg in value.args)
        )
    if isinstance(value, dict):
        return any(_has_object_fixture(g, x) for pair in value.items() for x in pair)
    if isinstance(value, (list, tuple)):
        return any(_has_object_fixture(g, x) for x in value)
    return False


def _contains_construction(g, value):
    if isinstance(value, (g.RO, g.OB, g.ST, g.FH, g.DMX)) or (
        isinstance(value, g.X) and isinstance(value.dom, (g.AD, g.OF, g.DP))
    ):
        return True
    if isinstance(value, dict):
        return any(
            _contains_construction(g, item) for pair in value.items() for item in pair
        )
    if isinstance(value, (list, tuple)):
        return any(_contains_construction(g, item) for item in value)
    return False


def _fixture_tree(g, sympy_bela, value, *, literal_snapshots=False):
    """Construction data, evaluated natively before the result is published.

    A Python-exported object cannot be turned back into native authority;
    constructing fresh fixtures in the engine mirrors the standalone C test.
    """
    if (
        literal_snapshots
        and isinstance(value, (dict, list, tuple))
        and not _contains_construction(g, value)
    ):
        # Literal C containers are value snapshots, not newly allocated native
        # mutable-object owners. Defer only containers with construction steps.
        return ("value", c_arg(g, sympy_bela, value))
    if isinstance(value, g.X) and isinstance(value.dom, (g.AD, g.OF, g.DP)):
        # Match C's AD_/DC_ and typed Domain.from_sympy construction. Keep
        # the element native until the target call, rather than re-importing
        # an exported Python DMF snapshot as a different polynomial owner.
        domain = value.dom
        ground = ("value", c_arg(g, sympy_bela, g.D(domain.ground)))
        symbols = tuple(("value", c_arg(g, sympy_bela, g.E(s))) for s in domain.symbols)
        if type(domain) is g.DP:
            ring = ("call", "Domain.poly_ring", (ground, *symbols))
        elif isinstance(domain, g.AD):
            ring = (
                "call",
                "_obj_fixture_call",
                (
                    ("value", "Domain.old_poly_ring"),
                    ("value", (ground, *symbols)),
                    ("value", (("order", ("value", domain.order)),)),
                ),
            )
            if domain.ideal is not None:
                ideal = _fixture_tree(g, sympy_bela, [g.E(x) for x in domain.ideal])
                ring = ("call", "Ring.quotient_ring", (ring, ideal))
        else:
            ring = ("call", "Domain.old_frac_field", (ground, *symbols))
        expression = ("value", c_arg(g, sympy_bela, g.E(value.text)))
        return ("call", "Domain.from_sympy", (ring, expression))
    if isinstance(value, g.RG):
        # RG_ constructs a fresh PolyRing through ring(). Use the native
        # class identity: the Python process has captured ring()'s runtime
        # default, which would transfer Op::run (and RNG authority) to PyHost.
        ground, _, symbols = str(value).partition("[")
        return (
            "object",
            "sympy.polys.rings.PolyRing",
            (
                ("value", symbols.rstrip("]")),
                ("value", c_arg(g, sympy_bela, g.D(ground))),
            ),
            (),
        )
    if isinstance(value, g.AM) and literal_snapshots:
        # AM_ constructs a native module for C's by-value arguments; native
        # elements must stay in that authority domain. Explicit OB constructor
        # arguments instead retain their original runtime-protocol fixtures.
        def tree(item):
            return _fixture_tree(g, sympy_bela, item, literal_snapshots=literal_snapshots)

        domain = value.ring
        ground = ("value", c_arg(g, sympy_bela, g.D(domain.ground)))
        symbols = tuple(tree(g.E(s)) for s in domain.symbols)
        ring = (
            "call",
            "_obj_fixture_call",
            (
                ("value", "Domain.old_poly_ring"),
                ("value", (ground, *symbols)),
                ("value", (("order", ("value", domain.order)),)),
            ),
        )
        if domain.ideal is not None:
            ring = (
                "call",
                "Ring.quotient_ring",
                (ring, tree([g.E(x) for x in domain.ideal])),
            )
        owner = "QuotientRing" if domain.ideal is not None else "PolynomialRingBase"
        free = ("call", f"{owner}.free_module", (ring, tree(value.rank)))
        subop = (
            "FreeModuleQuotientRing.submodule"
            if domain.ideal is not None
            else "FreeModulePolyRing.submodule"
        )
        if value.kind == "subquotient":
            killed = (
                "call",
                subop,
                (free, *(tree([g.E(x) for x in row]) for row in value.killed)),
            )
            free = ("call", "FreeModule.quotient_module", (free, killed))
        if value.kind == "free":
            return free
        sub = (
            "call",
            "QuotientModule.submodule" if value.kind == "subquotient" else subop,
            (free, *(tree([g.E(x) for x in row]) for row in value.generators)),
        )
        return (
            ("call", "FreeModule.quotient_module", (free, sub))
            if value.kind == "quotient"
            else sub
        )
    if isinstance(value, g.RO):
        # Mirror C's typed constructor-field record without publishing it.
        return (
            "call",
            "_object_new",
            (
                ("value", value.class_name),
                ("list", tuple(("value", key) for key in value.fields)),
                (
                    "list",
                    tuple(
                        _fixture_tree(g, sympy_bela, item, literal_snapshots=True)
                        for item in value.fields.values()
                    ),
                ),
            ),
        )
    # Match the standalone harness's DMX_/MRX_ constructors, rather than
    # borrowing a Python matrix now that its general object shape is supported.
    if isinstance(value, g.MRX):
        rep = (
            "call",
            "DDM.from_list",
            tuple(
                _fixture_tree(g, sympy_bela, item)
                for item in (g.K("DDM"), value.rows, value.shape, g.D(value.dom))
            ),
        )
        return ("call", "DDM.to_sdm", (rep,)) if value.sparse else rep
    if isinstance(value, g.DMX):
        return (
            "call",
            "DM",
            tuple(
                _fixture_tree(g, sympy_bela, item) for item in (value.rows, g.D(value.dom))
            ),
        )
    if isinstance(value, g.OB):
        return (
            "object",
            value.class_key,
            tuple(_fixture_tree(g, sympy_bela, x) for x in value.args),
            tuple((k, _fixture_tree(g, sympy_bela, v)) for k, v in value.fields.items()),
        )
    if isinstance(value, g.RO) and value.class_name == "types.SimpleNamespace":
        return (
            "record",
            value.class_name,
            tuple((k, _fixture_tree(g, sympy_bela, v)) for k, v in value.fields.items()),
        )
    if isinstance(value, g.ST):
        from sympy_bela._sympy_bela import _native_ops

        value = g.native_st_call(value)
        if not isinstance(value, g.ST):
            return _fixture_tree(g, sympy_bela, value, literal_snapshots=literal_snapshots)
        # A Python construction path may denote a function by its module,
        # whereas the table's short name omits that module prefix.
        name = next(
            (name for name, home, _ in _native_ops() if home == "sympy." + value.name),
            value.name,
        )
        return (
            "call",
            name,
            tuple(
                _fixture_tree(g, sympy_bela, x, literal_snapshots=literal_snapshots)
                for x in value.args
            ),
        )
    if isinstance(value, g.FH):
        return ("function", g.sympy_arg(sympy_bela, g.E(str(value))))
    if isinstance(value, dict):
        return (
            "dict_snapshot" if literal_snapshots else "dict",
            tuple(
                (
                    _fixture_tree(g, sympy_bela, k, literal_snapshots=literal_snapshots),
                    _fixture_tree(g, sympy_bela, v, literal_snapshots=literal_snapshots),
                )
                for k, v in value.items()
            ),
        )
    if isinstance(value, (list, tuple)):
        return (
            "tuple"
            if isinstance(value, tuple)
            else "list_snapshot"
            if literal_snapshots
            else "list",
            tuple(
                _fixture_tree(g, sympy_bela, x, literal_snapshots=literal_snapshots)
                for x in value
            ),
        )
    return ("value", c_arg(g, sympy_bela, value))


def compare_cases(ops=None) -> tuple[list, int, int]:
    """Every verifier case through the Python adapter and as C runs it:
    differences ``(op, args, kwargs, python, c)``, comparisons, and the
    cases C cannot express (an argument with no C value, or an operation
    C reports unsupported natively)."""
    sys.path.insert(0, str(ROOT / "just"))
    import just.capi.gen_capi_native_tests as g
    from just.native import _native_cases

    cases = g.CASES + _native_cases.CASES
    diffs, n, skipped = [], 0, 0
    for op, args, kwargs in cases:
        if ops and op not in ops:
            continue
        if op in g.C_FUNCTIONAL:
            continue
        r = case_outcomes(op, args, kwargs)
        if r is None:
            skipped += 1
            continue
        py, c = r
        n += 1
        if py != c:
            diffs.append((op, args, kwargs, py, c))
    return diffs, n, skipped


def case_outcomes(op, args, kwargs, *, observe=None):
    """``(python, c)`` outcomes of one case, or None when C cannot express
    it (also used by the table-driven fuzzer, ``just/fuzzing/_fuzz_table_run.py``)."""
    sys.path.insert(0, str(ROOT / "just"))
    import sympy
    import sympy_bela.sympy as sympy_bela
    from sympy_bela._sympy_bela import NativeCallError, _native_call_as_c

    import just.capi.gen_capi_native_tests as g

    try:
        # DDM.from_list calls its receiver. Use an actual class token, just
        # like the standalone C fixture, rather than a plain name string.
        c_args = args[1:] if g.static_receiver(sympy, op, args) else args
        deferred = _has_object_fixture(g, (c_args, kwargs)) or (
            op in g.SEEDED_POLYNOMIALS and any(isinstance(a, g.RG) for a in c_args)
        )
        pa = [
            (("value", g.sympy_arg(sympy_bela, a)) if deferred else g.sympy_arg(sympy_bela, a))
            if op == "DDM.from_list" and isinstance(a, g.K)
            else _fixture_tree(g, sympy_bela, a, literal_snapshots=True)
            if deferred
            else None
            if isinstance(a, g.LT)
            else str(a)
            if isinstance(a, g.K)
            else c_arg(g, sympy_bela, a)
            for a in c_args
        ]
        pk = {
            k: _fixture_tree(g, sympy_bela, v, literal_snapshots=True)
            if deferred
            else c_arg(g, sympy_bela, v)
            for k, v in kwargs.items()
        }
    except Exception:  # noqa: BLE001
        return None
    if op in g.C_FUNCTIONAL and pa and not deferred:
        # An in-place method: C mutates an engine-owned mutable matrix and
        # returns None, as Python does with its mutable matrix.
        try:
            pa[0] = _native_call_as_c("_mutable_matrix", (pa[0],), {})
        except Exception:  # noqa: BLE001 - not a matrix: nothing to compare
            return None
    py = (
        g.call(sympy_bela, op, args, kwargs, render=lambda r: _case_result(r, op))
        if op == "_dict_reorder"
        else g.call(sympy_bela, op, args, kwargs, observe=observe)
    )
    if op in g.SEEDED_POLYNOMIALS:
        # Reproduce the standalone C fixture's stream precondition;
        # the Python adapter and native host own separate generators.
        _native_call_as_c(
            "_random_seed", (None, 0), {"stream": g.SEEDED_POLYNOMIALS[op]}
        )
    try:
        if deferred:
            r = _native_call_as_c(
                "_obj_fixture_call",
                (op, tuple(pa), tuple(pk.items())),
                {"observe": True},
            )
        else:
            try:
                r = _native_call_as_c(op, tuple(pa), pk)
            except TypeError as error:
                if not str(error).startswith(
                    (
                        "no C value",
                        "cannot export a natively created dict with a ",
                        "cannot export a natively created set with a ",
                    )
                ):
                    raise
                # Some typed intermediate results cannot round-trip through
                # Python. Retry the entire construction natively, as the
                # standalone C verifier does; never exclude such a pipeline.
                deferred = True
                pa = [
                    _fixture_tree(g, sympy_bela, value, literal_snapshots=True)
                    for value in c_args
                ]
                pk = {
                    key: _fixture_tree(g, sympy_bela, value, literal_snapshots=True)
                    for key, value in kwargs.items()
                }
                r = _native_call_as_c(
                    "_obj_fixture_call",
                    (op, tuple(pa), tuple(pk.items())),
                    {"observe": True},
                )
        # A native dictionary can own keys outside the runtime-publication
        # whitelist. Observe that genuine result in place, as the standalone
        # C verifier does, rather than exporting a replacement/snapshot owner.
        c = (
            r[1]
            if deferred
            and isinstance(r, tuple)
            and len(r) == 2
            and type(r[0]) is str
            and r[0] == "<native-owner-observation-v1>"
            and isinstance(r[1], str)
            else None
        )
        if observe is not None and c is None and not deferred:
            observe("c", op, pa, pk, r)
        if c is None and hasattr(r, "__next__") and not isinstance(r, sympy_bela.Basic):
            # A generator: its items, as the verifier compares them.
            try:
                # Match the standalone C generator: preserve order,
                # duplicates and unhashable items for native iterators.
                r = set(r) if op in g.C_PYTHON_ONLY else g.drain(r)
            except Exception as e:  # noqa: BLE001 - the error is the result
                c = (type(e).__name__, str(e))
        if c is None:
            from just.native._native_observe import (
                CLASS_HASH_OBSERVATION,
                CLASS_HASH_OPERATIONS,
            )

            if op in CLASS_HASH_OPERATIONS and py == CLASS_HASH_OBSERVATION:
                receiver = _fixture_tree(g, sympy_bela, args[0])
                klass = (
                    "call",
                    "_obj_attr_get",
                    (receiver, ("value", "__class__")),
                )
                field = CLASS_HASH_OPERATIONS[op]
                data = klass
                if field is not None:
                    part = ("call", "_obj_attr_get", (receiver, ("value", field)))
                    data = ("tuple", (klass, part))
                expected = _native_call_as_c(
                    "_obj_fixture_call", ("_obj_hash", (data,), ()), {}
                )
                c = (
                    CLASS_HASH_OBSERVATION
                    if type(r) is int and r == expected
                    else _case_result(r, op)
                )
            else:
                c = _case_result(r, op)
            if op in g.ALPHA_RENAMED and isinstance(c, str):
                c = g.alpha_rename_dummies(c)
    except NativeCallError as e:
        c = (e.args[0], e.args[1])
    except TypeError as e:
        if str(e).startswith("no C value"):
            return None
        if str(e) != "unsupported runtime object class" and not str(e).startswith(
            (
                "no Python class registered for ",
                "cannot export a natively created dict with a ",
                "cannot export a natively created set with a ",
            )
        ):
            raise
        # Publication is not execution. This also covers owners whose nested
        # attributes contain non-publishable keys (not just a top-level dict).
        # Rebuild the original fixtures and
        # observe the genuine native owner, just as the standalone C client
        # does. Never substitute a mathematical snapshot or skip this case.
        observed = _native_call_as_c(
            "_obj_fixture_call",
            (
                op,
                tuple(_fixture_tree(g, sympy_bela, v) for v in c_args),
                tuple((k, _fixture_tree(g, sympy_bela, v)) for k, v in kwargs.items()),
            ),
            {"observe_all": True},
        )
        assert (
            isinstance(observed, tuple)
            and observed[0] == "<native-owner-observation-v1>"
        )
        c = observed[1]
    if isinstance(c, tuple) and unsupported_in_c(f"err:{c[0]}: {c[1]}"):
        return None
    return py, c


def case_key(d) -> str:
    """A case difference's line in the known list."""
    op, args, kwargs = d[0], d[1], d[2]
    return f"case\t{op}\t{args!r} {kwargs!r}"


def known() -> set[str]:
    if not KNOWN.exists():
        return set()
    lines = KNOWN.read_text(encoding="utf-8").splitlines()
    return {ln for ln in lines if ln and not ln.startswith("#")}


def current() -> set[str]:
    """Every difference now, as known-list lines."""
    diffs, _, _ = compare_cases()
    return {case_key(d) for d in diffs}


def main() -> None:
    p = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    p.add_argument("ops", nargs="*", metavar="OP", help="only the cases of OPs")
    p.add_argument(
        "--write-known",
        action="store_true",
        help="record the current differences as the known list",
    )
    p.add_argument("--show", type=int, default=40, help="differences to print")
    args = p.parse_args()
    if args.write_known:
        lines = sorted(current())
        KNOWN.write_text(
            "# Operations whose Python and C adapters still differ on a verifier\n"
            "# case (just/native/native_parity.py). A burn-down list: fix one, remove it.\n"
            + "".join(ln + "\n" for ln in lines),
            encoding="utf-8",
        )
        print(f"wrote {len(lines)} known differences to {KNOWN.relative_to(ROOT)}")
        return
    cdiffs, n, skipped = compare_cases(args.ops or None)
    print(f"{n} cases compared ({skipped} not expressible in C), {len(cdiffs)} differ")
    for op, a, kw, py, c in cdiffs[: args.show]:
        print(f"--- {op} {a} {kw}\n  py: {str(py)[:300]!r}\n  c:  {str(c)[:300]!r}")
    sys.exit(1 if cdiffs else 0)


if __name__ == "__main__":
    main()
