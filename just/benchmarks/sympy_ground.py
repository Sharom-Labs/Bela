"""SymPy timing backends; never use these overrides for reference generation."""

import os

GROUND_TYPES = ("python", "flint")
SYMPY_ENGINES = tuple(f"sympy-{ground}" for ground in GROUND_TYPES)


def timing_engines(engines, ground_types="both"):
    """Expand the user-facing ``sympy`` choice into isolated timing peers."""
    peers = SYMPY_ENGINES if ground_types == "both" else (f"sympy-{ground_types}",)
    return tuple(
        dict.fromkeys(
            peer
            for engine in engines
            for peer in (peers if engine == "sympy" else (engine,))
        )
    )


def timing_ground(engine):
    return engine.removeprefix("sympy-") if engine in SYMPY_ENGINES else None


def timing_module(engine):
    return "sympy" if timing_ground(engine) else engine


def timing_env(engine, env=None):
    """Set ground types before import in a new timing interpreter."""
    result = dict(os.environ if env is None else env)
    if ground := timing_ground(engine):
        result["SYMPY_GROUND_TYPES"] = ground
    return result


def check_ground_types(ground):
    """Fail visibly rather than labeling a Python fallback as FLINT."""
    from sympy.external.gmpy import GROUND_TYPES as actual

    if actual != ground:
        raise RuntimeError(f"requested SymPy ground types {ground!r}, got {actual!r}")


def fastest_sympy(records, key):
    """Return the fastest completed SymPy peer and its data, or None."""
    candidates = [
        (name, records[name])
        for name in SYMPY_ENGINES
        if name in records and records[name].get(key) is not None
    ]
    return min(candidates, key=lambda item: item[1][key], default=None)
