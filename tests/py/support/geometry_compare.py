"""Evaluate a source string with bela and with SymPy, for comparing the
geometry results (or errors) exactly."""

import warnings

from module_namespace import public


def namespace(M):
    """The public names of module ``M``, with a few symbols."""
    ns = public(M)
    import importlib

    for mod in (
        "geometry.entity",
        "geometry.util",
        "geometry.polygon",
        "geometry.line",
    ):
        m = importlib.import_module(f"{M.__name__}.{mod}")
        for k in (
            "translate",
            "scale",
            "rotate",
            "_asa",
            "_sss",
            "_sas",
            "find",
            "are_coplanar",
        ):
            if hasattr(m, k) and k not in ("translate", "scale", "rotate"):
                ns[k] = getattr(m, k)
        if mod == "geometry.entity":
            ns.update(
                translate_m=m.translate,
                scale_m=m.scale,
                rotate_m=m.rotate,
                GeometryEntity=m.GeometryEntity,
            )
    ns.update(
        S=M.S,
        x=M.Symbol("x", real=True),
        y=M.Symbol("y", real=True),
        a=M.Symbol("a"),
        b=M.Symbol("b"),
        t=M.Symbol("t", real=True),
        u=M.Symbol("u", real=True),
        k=M.Symbol("k", positive=True),
    )
    return ns


def show(M, v):
    if isinstance(v, M.Basic):
        return M.srepr(v)
    if isinstance(v, (set, frozenset)):
        return sorted(show(M, i) for i in v)
    if isinstance(v, dict):
        return sorted((show(M, k), show(M, w)) for k, w in v.items())
    if isinstance(v, (list, tuple)):
        return type(v).__name__, [show(M, i) for i in v]
    return repr(v)


def run(M, src):
    ns = namespace(M)
    with warnings.catch_warnings(record=True) as w:
        warnings.simplefilter("always")
        try:
            v = eval(src, ns)
        except Exception as e:  # noqa: BLE001 - compare the error
            return f"ERR {type(e).__name__}", len(w)
    return show(M, v), len(w)
