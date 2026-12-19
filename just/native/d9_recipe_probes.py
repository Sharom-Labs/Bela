# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Minimal owner-facing probes, run with the project Python under CPU slots.

    just slots -n 1 -- uv run python just/native/d9_recipe_probes.py

These report observations, not skips, exclusions or completeness claims.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import importlib
import json

import sympy
import sympy_bela.sympy as sympy_bela
from sympy.assumptions.cnf import CNF
from sympy.combinatorics.rewritingsystem_fsm import StateMachine
from sympy.physics.secondquant import BosonicBasis
from sympy_bela import _sympy_bela


def observe(fn):
    try:
        return {"value": repr(fn())}
    except Exception as exc:  # noqa: BLE001 - exact diagnostic is the observation
        return {"error": type(exc).__name__, "message": str(exc)}


def main():
    call = _sympy_bela._native_call_as_c
    function = ("function", "besselj(n,z)")
    table = ("dict", ((function, ("value", 1)),))

    def source_cnf_add():
        cnf = CNF()
        cnf.add(sympy.Symbol("x"))
        return len(cnf.clauses)

    def native_empty_class_export():
        module = importlib.import_module("sympy_bela.physics.secondquant")
        obj = call("_obj_construct", ("sympy.physics.secondquant.BosonicBasis",), {})
        return type(obj) is module.BosonicBasis, vars(obj)

    def exception_arguments(make):
        try:
            make()
        except Exception as error:  # noqa: BLE001 - report the actual error payload
            return type(error).__name__, tuple(type(arg).__name__ for arg in error.args)
        return None

    probes = {
        "unhashable_list_dict_membership": {
            "source": observe(lambda: [] in {}),
            "native": observe(
                lambda: call(
                    "_obj_fixture_call",
                    (
                        "_obj_slot",
                        (("dict", ()), ("value", "contains"), ("list", ())),
                        (),
                    ),
                    {},
                )
            ),
        },
        "empty_class_export_after_import": {
            "source": observe(
                lambda: (type(BosonicBasis()) is BosonicBasis, vars(BosonicBasis()))
            ),
            "native": observe(native_empty_class_export),
        },
        "inconsistent_assumptions_argument_types": {
            "source": observe(
                lambda: exception_arguments(
                    lambda: sympy.Symbol("x", positive=True, negative=True)
                )
            ),
            "public_bela": observe(
                lambda: exception_arguments(
                    lambda: sympy_bela.Symbol("x", positive=True, negative=True)
                )
            ),
        },
        "fresh_cnf_add": {
            "source": observe(source_cnf_add),
            "native": observe(
                lambda: call(
                    "_obj_fixture_call",
                    (
                        "_obj_call",
                        (
                            ("object", "sympy.assumptions.cnf.CNF", (), ()),
                            ("value", "add"),
                            ("value", sympy_bela.Symbol("x")),
                        ),
                        (),
                    ),
                    {},
                )
            ),
        },
        "function_dictionary_key": {
            "source": observe(lambda: sympy.besselj in {sympy.besselj: 1}),
            "native": observe(
                lambda: call(
                    "_obj_fixture_call",
                    ("_obj_slot", (table, ("value", "contains"), function), ()),
                    {},
                )
            ),
        },
        "list_invalid_index": {
            "source": observe(lambda: [1].__getitem__(None)),
            "native": observe(
                lambda: call(
                    "_obj_fixture_call",
                    (
                        "_obj_slot",
                        (
                            ("list", (("value", 1),)),
                            ("value", "getitem"),
                            ("value", None),
                        ),
                        (),
                    ),
                    {},
                )
            ),
        },
        "list_missing_index": {
            "source": observe(lambda: [].index(1)),
            "native": observe(
                lambda: call(
                    "_obj_fixture_call",
                    ("_obj_call", (("list", ()), ("value", "index"), ("value", 1)), ()),
                    {},
                )
            ),
        },
        "default_constructor_arity": {
            "source": observe(lambda: vars(BosonicBasis(1))),
            "native": observe(
                lambda: call(
                    "_obj_fixture_call",
                    (
                        "_obj_vars",
                        (
                            (
                                "object",
                                "sympy.physics.secondquant.BosonicBasis",
                                (("value", 1),),
                                (),
                            ),
                        ),
                        (),
                    ),
                    {},
                )
            ),
        },
        "shared_list_printing": {
            "source": observe(lambda: sympy.sstr([1])),
            "native": observe(
                lambda: call(
                    "_obj_fixture_call",
                    ("sstr", (("list", (("value", 1),)),), ()),
                    {},
                )
            ),
        },
        "plain_instance_printing": {
            "source": observe(lambda: sympy.sstr(StateMachine("probe", []))),
            "native": observe(
                lambda: call(
                    "_obj_fixture_call",
                    (
                        "sstr",
                        (
                            (
                                "object",
                                "sympy.combinatorics.rewritingsystem_fsm.StateMachine",
                                (("value", "probe"), ("list", ())),
                                (),
                            ),
                        ),
                        (),
                    ),
                    {},
                )
            ),
        },
        "domain_element_numerator": {
            "source": observe(lambda: sympy.QQ(1, 2).numerator),
            "native": observe(
                lambda: call("_obj_attr_get", (sympy_bela.QQ(1, 2), "numerator"), {})
            ),
        },
        "polynomial_domain_generators": {
            "source": observe(lambda: sympy.QQ.old_poly_ring(sympy.Symbol("x")).gens),
            "native": observe(
                lambda: call(
                    "_obj_attr_get",
                    (sympy_bela.QQ.old_poly_ring(sympy_bela.Symbol("x")), "gens"),
                    {},
                )
            ),
        },
        "polynomial_domain_dtype": {
            "source": observe(lambda: sympy.QQ.old_poly_ring(sympy.Symbol("x")).dtype),
            "native": observe(
                lambda: call(
                    "_obj_attr_get",
                    (sympy_bela.QQ.old_poly_ring(sympy_bela.Symbol("x")), "dtype"),
                    {},
                )
            ),
        },
        "polynomial_domain_zero": {
            "source": observe(lambda: sympy.QQ.old_poly_ring(sympy.Symbol("x")).zero),
            "native": observe(
                lambda: call(
                    "_obj_attr_get",
                    (sympy_bela.QQ.old_poly_ring(sympy_bela.Symbol("x")), "zero"),
                    {},
                )
            ),
        },
        "domain_zero": {
            "source": observe(lambda: sympy.QQ.zero),
            "native": observe(lambda: call("_obj_attr_get", (sympy_bela.QQ, "zero"), {})),
        },
        "domain_one": {
            "source": observe(lambda: sympy.QQ.one),
            "native": observe(lambda: call("_obj_attr_get", (sympy_bela.QQ, "one"), {})),
        },
        "domain_element_denominator": {
            "source": observe(lambda: sympy.QQ(1, 2).denominator),
            "native": observe(
                lambda: call("_obj_attr_get", (sympy_bela.QQ(1, 2), "denominator"), {})
            ),
        },
        "domain_field_method": {
            "source": observe(lambda: sympy.QQ.get_field()),
            "native": observe(lambda: call("_obj_call", (sympy_bela.QQ, "get_field"), {})),
        },
        "domain_convert_callback": {
            "source": observe(lambda: callable(sympy.QQ.convert)),
            "native": observe(lambda: call("_obj_attr_get", (sympy_bela.QQ, "convert"), {})),
        },
        "polynomial_degree_dispatch": {
            "source": observe(
                lambda: sympy.Poly("x**2 + 1", sympy.Symbol("x")).degree()
            ),
            "native": observe(
                lambda: call(
                    "_obj_call",
                    (sympy_bela.Poly("x**2 + 1", sympy_bela.Symbol("x")), "degree"),
                    {},
                )
            ),
        },
        "polynomial_rep_attribute": {
            "source": observe(
                lambda: sympy.Poly("x**2 + 1", sympy.Symbol("x")).rep.to_list()
            ),
            "native": observe(
                lambda: call(
                    "_obj_attr_get",
                    (sympy_bela.Poly("x**2 + 1", sympy_bela.Symbol("x")), "rep"),
                    {},
                )
            ),
        },
        "polynomial_method_dispatch": {
            "source": observe(
                lambda: sympy.Poly("x**2 + 1", sympy.Symbol("x")).all_coeffs()
            ),
            "native": observe(
                lambda: call(
                    "_obj_call",
                    (sympy_bela.Poly("x**2 + 1", sympy_bela.Symbol("x")), "all_coeffs"),
                    {},
                )
            ),
        },
        "expression_is_add": {
            "source": observe(lambda: (sympy.Symbol("x") + 1).is_Add),
            "native": observe(
                lambda: call("_obj_attr_get", (sympy_bela.Symbol("x") + 1, "is_Add"), {})
            ),
        },
        "expression_ordered_terms": {
            "source": observe(lambda: (sympy.Symbol("x") + 1).as_ordered_terms()),
            "native": observe(
                lambda: call(
                    "_obj_call", (sympy_bela.Symbol("x") + 1, "as_ordered_terms"), {}
                )
            ),
        },
        "unevaluated_star_expansion": {
            "source": observe(lambda: sympy.sin(*None, evaluate=False)),
            "available_tuple_primitive": observe(
                lambda: sympy.sin(*tuple(None), evaluate=False)
            ),
        },
        "function_evaluate_keyword": {
            "source": observe(lambda: sympy.sin(0, evaluate=False)),
            "native": observe(
                lambda: call("_native_invoke", (sympy_bela.sin, 0), {"evaluate": False})
            ),
        },
        "operator_coefficient_list_reverse": {
            "source": observe(lambda: [1, 0, 1].reverse()),
            "native": observe(lambda: call("_obj_call", ([1, 0, 1], "reverse"), {})),
        },
        "expression_free_symbols": {
            "source": observe(lambda: sympy.Symbol("x").free_symbols),
            "native": observe(
                lambda: call("_obj_attr_get", (sympy_bela.Symbol("x"), "free_symbols"), {})
            ),
        },
    }
    print(json.dumps(probes, indent=2))


if __name__ == "__main__":
    main()
