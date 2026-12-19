"""Shared quantum bindings; do not trigger quantum imports from core callers."""
from sympy_bela._physics_native import q_fn

__all__ = ["q_fn"]
