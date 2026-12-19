"""Literal corrections for unbounded real interval scalar multiplication."""

import json
from pathlib import Path

_data = json.loads(
    (
        Path(__file__).parents[2] / "calculus/data/accumbounds_real_scalar.json"
    ).read_text()
)
CORRECTIONS = {
    ("bounds.real-scalar", name): (tuple(row["old"]), tuple(row["expected"]))
    for table in ("cases", "primitive")
    for name, row in _data[table].items()
}
_compositions = json.loads(
    (
        Path(__file__).resolve().parent
        / "../../fuzz/core/data/bounds_scalar_compositions.json"
    ).read_text()
)
for _case in _compositions["cases"]:
    _spec = _case["spec"]
    if _spec["kind"] == "derivative":
        _key = ("bounds.scalar-derivative", _spec["source"], _spec["order"])
    else:
        _key = (
            "bounds.scalar-gcd",
            _spec["left"],
            _spec["right"],
            _spec["common"],
            _spec["operation"],
        )
    CORRECTIONS[_key] = (tuple(_case["old"]), tuple(_case["expected"]))

_function_compositions = json.loads(
    (
        Path(__file__).parents[2] / "functions/data/bounds_scalar_compositions.json"
    ).read_text()
)
for _case in _function_compositions["cases"]:
    _spec = _case["spec"]
    if _spec["kind"] == "complex":
        _key = ("bounds.scalar-complex", _spec["source"], _spec["deep"])
    elif _spec["kind"] == "hyperbolic":
        _key = ("bounds.scalar-hyperbolic", _spec["function"], _spec["source"])
    else:
        _key = ("bounds.scalar-trig", _spec["source"], _spec["operation"])
    CORRECTIONS[_key] = (tuple(_case["old"]), tuple(_case["expected"]))

_matrix_compositions = json.loads(
    (
        Path(__file__).parents[2] / "matrices/data/bounds_scalar_compositions.json"
    ).read_text()
)
for _case in _matrix_compositions["cases"]:
    _spec = _case["spec"]
    if _spec["kind"] == "det":
        _key = (
            "bounds.scalar-matrix-det",
            _spec["source"],
            _spec["matrix"],
            _spec["method"],
        )
    else:
        _key = ("bounds.scalar-matrix-rref", _spec["source"])
    _old, _expected = list(_case["old"]), list(_case["expected"])
    if _spec["kind"] == "rref":
        _old[2], _expected[2] = tuple(_old[2]), tuple(_expected[2])
    CORRECTIONS[_key] = (tuple(_old), tuple(_expected))

# Round-33 operator compositions: generated from the scoped Source correction,
# never from a Native result. Preserve each existing observation's container
# types (root dictionaries are compared as sorted lists of tuples).
_gate33 = json.loads(
    (
        Path(__file__).parents[2] / "calculus/data/bounds_gate33_compositions.json"
    ).read_text()
)
for _case in _gate33["cases"]:
    _spec = _case["spec"]
    _pair = []
    for _value in (_case["old"], _case["expected"]):
        if isinstance(_value, str):
            _pair.append((_value,))
        else:
            _value = list(_value)
            if _spec["kind"] == "roots" and _value[0] == "ok":
                _value[1] = [tuple(_item) for _item in _value[1]]
            _pair.append(tuple(_value))
    CORRECTIONS["bounds.operator-composition", json.dumps(_spec, sort_keys=True)] = (
        tuple(_pair)
    )

# Existing operator-dispatch regression observations; the whole literal
# expected outcomes above are reused, never adjusted using an actual result.
for _expression, _name in (
    ("(AccumBounds(-oo,oo))*(I)", "imaginary-right"),
    ("(I)*(AccumBounds(-oo,oo))", "imaginary-left"),
    ("(AccumBounds(-oo,oo))*(nan)", "nan-right"),
):
    _row = _data["primitive"][_name]
    CORRECTIONS["bounds.real-scalar", _expression] = (
        tuple(_row["old"]),
        tuple(_row["expected"]),
    )
