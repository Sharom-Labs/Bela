"""QuantityMapper's plain state, recursive maps and fixed-count errors."""

from _native_case_types import OB, E, T

KEY = "sympy.physics.units.dimensions._QuantityMapper"
CASES = [
    ("_QuantityMapper.__init__", [OB(KEY), 1], {"unused": None}),
    ("_QuantityMapper.__init__", [None], {}),
    ("_QuantityMapper.set_quantity_dimension", [OB(KEY), T("q"), E("1")], {}),
    ("_QuantityMapper.set_quantity_dimension", [OB(KEY), T("q"), E("2")], {}),
    ("_QuantityMapper.set_quantity_scale_factor", [OB(KEY), T("q"), E("3")], {}),
    ("_QuantityMapper.get_quantity_dimension", [OB(KEY), T("q")], {}),
    (
        "_QuantityMapper.get_quantity_dimension",
        [OB(KEY, _quantity_dimension_map={T("q"): 9}), T("q")],
        {},
    ),
    ("_QuantityMapper.get_quantity_scale_factor", [OB(KEY), T("q")], {}),
    (
        "_QuantityMapper.get_quantity_scale_factor",
        [OB(KEY, _quantity_scale_factors={T("q"): 7}), T("q")],
        {},
    ),
    (
        "_QuantityMapper.get_quantity_scale_factor",
        [
            OB(
                KEY,
                _quantity_scale_factors_global={T("q"): (2, T("r"))},
                _quantity_scale_factors={T("r"): 3},
            ),
            T("q"),
        ],
        {},
    ),
    (
        "_QuantityMapper.get_quantity_scale_factor",
        [OB(KEY, _quantity_scale_factors_global={T("q"): (2,)}), T("q")],
        {},
    ),
    (
        "_QuantityMapper.get_quantity_scale_factor",
        [OB(KEY, _quantity_scale_factors_global={T("q"): 1}), T("q")],
        {},
    ),
]
