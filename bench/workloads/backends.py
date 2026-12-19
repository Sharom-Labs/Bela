"""Symbolic backends for the benchmark workloads.

Each backend exposes ``sym(name)``, ``sin``, ``cos`` and ``sqrt``; workloads
otherwise use only Python operators and int constants, so the same workload
code runs on every library.
"""

from __future__ import annotations

import importlib.util
from collections.abc import Callable
from dataclasses import dataclass
from typing import Any


@dataclass(frozen=True)
class Backend:
    name: str
    sym: Callable[[str], Any]
    sin: Callable[[Any], Any]
    cos: Callable[[Any], Any]
    sqrt: Callable[[Any], Any]


def sympy_bela() -> Backend:
    import sympy_bela.sympy as s

    return Backend("sympy_bela", s.Symbol, s.sin, s.cos, s.sqrt)


def sympy() -> Backend:
    import sympy as sp

    return Backend("sympy", sp.Symbol, sp.sin, sp.cos, sp.sqrt)


def symengine() -> Backend:
    import symengine as se

    return Backend("symengine", se.Symbol, se.sin, se.cos, se.sqrt)


def casadi() -> Backend:
    import casadi as ca

    return Backend("casadi", ca.SX.sym, ca.sin, ca.cos, ca.sqrt)


ALL = {"sympy_bela": sympy_bela, "sympy": sympy, "symengine": symengine, "casadi": casadi}


def available() -> list[str]:
    return [n for n in ALL if importlib.util.find_spec(n) is not None]
