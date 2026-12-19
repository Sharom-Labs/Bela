"""Whole observations for the reviewed full-real-bounds scalar correction.

These are operator-dispatch compositions, not certificates that Taylor series
of oscillatory infinity or root formulae over interval coefficients are valid.
"""

import json
import re

from module_namespace import public


def composition_key(spec):
    return "bounds.operator-composition", json.dumps(spec, sort_keys=True)


def canonical_metadata(value):
    """Ignore only Dummy numeric identities, retaining their alias topology."""
    identities = {}

    def walk(item):
        if isinstance(item, str):

            def replace(match):
                index = identities.setdefault(match[1], len(identities))
                return f"dummy_index=D{index}"

            return re.sub(r"dummy_index=(-?\d+)", replace, item)
        if isinstance(item, (list, tuple)):
            return type(item)(walk(child) for child in item)
        return item

    return walk(value)


def expected_composition(spec, reference):
    from verified_sympy_bugs import CORRECTIONS, corrected  # avoid catalog cycles

    key = composition_key(spec)
    if key not in CORRECTIONS:
        return reference
    wrapped = isinstance(reference, str)
    reference = canonical_metadata(reference)
    expected = corrected(key, (reference,) if wrapped else reference)
    if wrapped:
        expected = expected[0]
    if "dummy_index=" not in repr(expected):
        return expected
    # Derived Dummy indices depend on Python's hash secret. Recompute SOURCE,
    # never Native, to bind these two exact reviewed observations to this
    # process's identities, checking the complete literal alias graph first.
    import sympy
    from accumbounds_real_scalar_reference import reference_accumbounds_real_scalar

    sympy.core.cache.clear_cache()
    with reference_accumbounds_real_scalar() as hits:
        current = observed(sympy, spec)
    sympy.core.cache.clear_cache()
    assert hits and all(value.is_extended_real is not True for value in hits)
    assert canonical_metadata(current) == expected
    return current


def literal_outcome(spec, value):
    if isinstance(value, str):
        return value
    value = list(value)
    if spec["kind"] == "roots" and value[0] == "ok" and isinstance(value[1], list):
        value[1] = [
            tuple(item) if isinstance(item, list) else item for item in value[1]
        ]
    return tuple(value)


def observed(module, spec):
    kind = spec["kind"]
    if kind == "function_taylor":
        x = module.Symbol("x")
        expression = getattr(module, spec["function"])(
            spec["sign"] * module.oo / (1 + x) ** spec["power"]
        )
        return module.srepr(getattr(expression, spec["method"])(x, 0, spec["n"]))
    ns = public(module)
    ns.update(x=module.Symbol("x"), y=module.Symbol("y"), z=module.Symbol("z"))
    try:
        if kind == "mul_bounds":
            result = getattr(eval(spec["source"], ns), spec["method"])(
                ns["x"], 0, spec["n"]
            )
        elif kind == "constant_integral":
            ns["x"] = eval(f'Symbol("x",{spec["assumptions"]})', ns)
            ns["f"] = eval(spec["source"], ns)
            result = eval(spec["operation"], ns)
        else:
            if kind == "roots":
                ns["e"] = module.Symbol("e", even=True)
            result = eval(spec["source"], ns)
        if kind == "roots":
            if isinstance(result, dict):
                return "ok", sorted((module.srepr(k), v) for k, v in result.items())
            if isinstance(result, list):
                return "ok", [
                    tuple(module.srepr(a) for a in item)
                    if isinstance(item, tuple)
                    else module.srepr(item)
                    for item in result
                ]
        representation = module.srepr(result)
        return representation if kind == "factor_limits" else ("ok", representation)
    except Exception as error:  # noqa: BLE001 - preserve the original observation
        if kind == "factor_limits":
            return f"ERR {type(error).__name__}"
        if kind == "pow_coeff":
            return "err", type(error).__name__, str(error)
        return "err", type(error).__name__
