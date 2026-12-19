"""Shared operation-table bindings used by the quantum class shells."""
import sys

from sympy_bela import _sympy_bela

q_fn = _sympy_bela._native_function("_q_fn", sys.modules[__name__])

q_sympify_sequence = _sympy_bela._native_function("_q_sympify_sequence", sys.modules[__name__])

q_new = _sympy_bela._native_function("_q_new", sys.modules[__name__])

q_raw = _sympy_bela._native_function("_q_raw", sys.modules[__name__])

q_attr = _sympy_bela._native_function("_q_attr", sys.modules[__name__])

q_dual_class = _sympy_bela._native_function("_q_dual_class", sys.modules[__name__])

q_default_args = _sympy_bela._native_function("_q_default_args", sys.modules[__name__])

q_method = _sympy_bela._native_function("_q_method", sys.modules[__name__])

q_call = _sympy_bela._native_function("_q_call", sys.modules[__name__])

q_dispatch = _sympy_bela._native_function("_q_dispatch", sys.modules[__name__])

q_represent = _sympy_bela._native_function("_q_represent", sys.modules[__name__])

q_wavefunction_call = _sympy_bela._native_function("_q_wavefunction_call", sys.modules[__name__])

q_dagger_loaded = _sympy_bela._native_function("_q_dagger_loaded", sys.modules[__name__])
