"""Binding the native methods of ``sympy_bela._sympy_bela.polys.matrices`` to the
shell classes ``DDM``, ``SDM`` and ``DomainMatrix``."""

from sympy_bela._sympy_bela.polys.matrices import NativeMethod


def bind(cls, module, methods=(), classmethods=(), properties=()):
    """Make the functions ``methods`` of ``module`` methods of ``cls`` (the
    instance is their first argument), ``classmethods`` class methods and
    ``properties`` read-only properties."""
    for name in methods:
        setattr(cls, name, NativeMethod(getattr(module, name)))
    for name in classmethods:
        setattr(cls, name, classmethod(getattr(module, name)))
    for name in properties:
        setattr(cls, name, property(getattr(module, name)))
