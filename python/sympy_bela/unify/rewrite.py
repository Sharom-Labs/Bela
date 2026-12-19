"""Rewrite rules built on unification (``sympy.unify.rewrite``)."""

from sympy_bela._sympy_bela.unify.rewrite import rewriterule as _rule

__all__ = ["rewriterule"]


def rewriterule(source, target, variables=(), condition=None, assume=None):
    """A function yielding the rewrites of an expression matching
    ``source`` into ``target`` (the matching runs in Rust)."""
    rule = _rule(source, target, variables, condition, assume)

    def rewrite_rl(expr, assumptions=True):
        yield from rule(expr, assumptions)

    return rewrite_rl
