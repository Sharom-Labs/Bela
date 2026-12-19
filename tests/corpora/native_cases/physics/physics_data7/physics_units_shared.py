"""Mutable unit registries, including unsympified arbitrary dimensions."""

from _native_case_types import UE, E

CASES = [
    (
        "Quantity.set_global_dimension",
        [
            UE("quantity", "native_registry_case"),
            UE("dimension", "native_dimension_case"),
        ],
        {},
    ),
    (
        "Quantity.set_global_dimension",
        [UE("quantity", "native_registry_case"), E("2")],
        {},
    ),
    (
        "Quantity.set_global_dimension",
        [UE("quantity", "native_registry_case"), None],
        {},
    ),
]
