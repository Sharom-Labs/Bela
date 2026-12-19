"""Thin views of engine-owned unit configuration and mapper fields."""

from sympy_bela import _sympy_bela as _r

# Complete source configuration. Extra caller attributes remain in __dict__.
_UNIT_FIELDS = (
    "name",
    "descr",
    "_base_units",
    "_units",
    "_dimension_system",
    "_derived_units",
    "_quantity_dimension_map",
    "_quantity_scale_factors",
)


def copy_view(self):
    import copy

    reduced = self.__reduce_ex__(4)
    if isinstance(reduced, str):
        return self
    reduced = list(reduced)
    if len(reduced) > 2:
        state = reduced[2]
        slots = None
        if isinstance(state, tuple) and len(state) == 2:
            state, slots = state
        if isinstance(state, dict):
            state = state.copy()
            if "_shared_pending" in state:
                state["_shared_pending"] = state["_shared_pending"].copy()
            if "_shared_state" in state:
                state["_shared_state"] = copy.copy(state["_shared_state"])
        reduced[2] = (state, slots) if slots is not None else state
    return copy._reconstruct(self, None, *reduced)


def field(kind, name):
    if name == "_shared_state":
        fields = _UNIT_FIELDS if kind == "UnitSystem" else ("_node",)
        return _r._SharedRecordHandle(kind, fields)
    return _r._SharedField(name, normalize_missing=True, lazy=kind == "UnitSystem")
