"""A module's names as an eval namespace, without dir() and getattr() per name."""

from types import ModuleType


def public(module, hidden: str = "_") -> dict:
    """``{k: getattr(module, k) for k in dir(module) if not k.startswith(hidden)}``.

    For a plain module, dir() lists its ``__dict__`` and getattr() reads it,
    so read the ``__dict__`` directly (a fresh dict each call; about a quarter
    of the cost). Anything else, or a module with its own ``__dir__`` or
    ``__getattr__``, takes the dir()/getattr() path.
    """
    names = vars(module)
    if type(module) is not ModuleType or "__dir__" in names or "__getattr__" in names:
        return {k: getattr(module, k) for k in dir(module) if not k.startswith(hidden)}
    return {k: v for k, v in names.items() if not k.startswith(hidden)}
