"""The distribution classes of ``crv_types``, ``drv_types`` and
``frv_types``, made from the table in Rust (``bela_stats``):
each is its base class with SymPy's name, parameter names and ``check``."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.stats as _st
from sympy_bela.core import sympify as _sympify


def _check(name):
    def check(*args):
        _st.dist_check(_st.new(name, *map(_sympify, args)))

    return staticmethod(check)


def make_classes(namespace, module, base, own=()):
    """Define the distribution classes of ``sympy.stats.<module>`` in
    ``namespace`` (except those of ``own``, defined by hand), subclasses of
    ``base``, and register them."""
    made = {}
    for name, mod in _st.classes():
        if mod != module or name in own:
            continue
        spec = _st.argnames(name)
        ns = {"__slots__": (), "__module__": namespace["__name__"]}
        if spec is not None:
            ns["_argnames"] = tuple(spec[0])
            ns["check"] = _check(name)
        cls = type(name, (base,), ns)
        namespace[name] = cls
        made[name] = cls
    _r._register_more(made)
    return made


def rv(symbol, cls, args, **kwargs):
    """The random symbol of a single space of the distribution
    ``cls(*args)`` (a compound space if a parameter is random), checked
    unless ``check=False``."""
    from sympy_bela.stats.rv import _symbol_converter

    args = [_sympify(a) for a in args]
    name = cls if isinstance(cls, str) else cls.__name__
    return _st.rv(_symbol_converter(symbol), name, args, kwargs.pop("check", True))
