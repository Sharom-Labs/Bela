"""Methods and properties of the vector classes that call into Rust
(``bela_vector``): ``_r._vec(name, obj, *args)``."""

import sympy_bela._sympy_bela as _r


def method(name):
    """A method ``obj.name(*args)``."""

    def m(self, *args):
        return _r._vec(name, self, *args)

    m.__name__ = name
    return m


def kwmethod(name, params):
    """A method ``obj.name(...)`` whose parameters ``params`` (names, those
    after ``*`` optional) may be passed by position or keyword."""
    names = params.replace("*", " ").split()

    def m(self, *args, **kwargs):
        vals = list(args) + [None] * (len(names) - len(args))
        for k, v in kwargs.items():
            vals[names.index(k)] = v
        return _r._vec(name, self, *vals)

    m.__name__ = name
    return m


def bind(cls, methods="", props=""):
    """Give ``cls`` the methods and properties named (space-separated)."""
    for n in methods.split():
        setattr(cls, n, method(n))
    for n in props.split():
        setattr(cls, n, property(method(n)))


def new(cls, *args, **options):
    """``cls(*args)``: the node of the class named as ``cls``."""
    return _r._vec_new(cls.__name__, *args)
