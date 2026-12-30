"""A module's names as an eval namespace, without dir() and getattr() per name."""

from operator import is_
from types import ModuleType


def public(module, hidden: str = "_") -> dict:
    """``{k: getattr(module, k) for k in dir(module) if not k.startswith(hidden)}``.

    dir() of a plain module lists its ``__dict__`` and getattr() finds those
    names there, so read the ``__dict__`` directly. Many tests ask for the same
    module: its answer is kept until the ``__dict__`` changes, and each call
    returns a fresh dict. Anything else, or a module with its own ``__dir__``,
    takes the dir()/getattr() path every time.
    """
    names = vars(module)
    if type(module) is not ModuleType or "__dir__" in names:
        return {k: getattr(module, k) for k in dir(module) if not k.startswith(hidden)}
    keys, values, found = _FOUND.get((module, hidden), ((), (), None))
    if (
        found is None
        or len(keys) != len(names)
        or not all(map(is_, values, names.values()))
        or keys != tuple(names)
    ):
        found = {k: v for k, v in names.items() if not k.startswith(hidden)}
        _FOUND[module, hidden] = tuple(names), tuple(names.values()), found
    return dict(found)


# (module, hidden): (all its names then, their values, its public names).
_FOUND: dict = {}
