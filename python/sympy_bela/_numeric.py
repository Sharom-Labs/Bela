"""The compiled numeric evaluator, as ``lambdify(modules="bela")``, and as
an array function of its own."""

import math
import warnings


class LambdifyFallbackWarning(UserWarning):
    """``lambdify(modules="bela")`` used ordinary ``lambdify`` instead."""


def lambdified(args, expr, otherwise, refused=None, *, broadcast_constants=False):
    """The function of ``lambdify(args, expr, modules="bela")``.

    ``otherwise()`` makes the ordinary one, for what Bela has no compiled
    function for: the option ``refused``, a kind of argument or result, an
    expression without a numerical value, or, in a call, a value that isn't a
    machine number.
    """
    from sympy_bela._engine_tools import compile_numeric

    inputs, outputs = [], []
    try:
        if refused is not None:
            raise NotImplementedError(refused)
        in_shape = _shape(args, inputs, "argument")
        out_shape = _shape(expr, outputs, "result")
        program = compile_numeric(inputs, outputs, any_function=True)
    except (NotImplementedError, OverflowError, TypeError, ValueError) as error:
        _warn(str(error), 4)
        return otherwise()
    in_shape = [None] if in_shape is None else list(in_shape)
    function = _function(program, in_shape, out_shape, otherwise, broadcast_constants)
    _describe(function, args, expr)
    return function


def _warn(reason, level):
    warnings.warn(
        f'lambdify(modules="bela") uses ordinary lambdify: {reason}',
        LambdifyFallbackWarning,
        stacklevel=level + 1,
    )


def _shape(value, found, role):
    """The form of nested arguments or results, with their numbers in
    ``found``: None for a number, and "rows,columns" for a matrix."""
    from sympy_bela.core import Expr, Tuple
    from sympy_bela.matrices import MatrixBase

    if isinstance(value, Tuple):
        value = tuple(value)
    if type(value) in (list, tuple):
        return type(value)([_shape(v, found, role) for v in value])
    if isinstance(value, MatrixBase) and role == "result":
        if "Sparse" in type(value).__name__:
            raise NotImplementedError("a sparse matrix as a result")
        found.extend(value.flat())
        return f"{value.rows},{value.cols}"
    if isinstance(value, (Expr, int, float, complex)):
        found.append(value)
        return None
    raise NotImplementedError(f"{type(value).__name__} as {role}")


def _function(program, in_shape, out_shape, otherwise, broadcast_constants):
    plain = program.scalar_function(in_shape, out_shape)
    count = len(in_shape)
    ordinary = None

    def _lambdifygenerated(*values, **named):
        nonlocal ordinary
        if named:
            values = _lambdifygenerated.__signature__.bind(*values, **named).args
        if len(values) != count:
            raise TypeError(f"expected {count} arguments, got {len(values)}")
        result = plain(*values)
        if result is not None:
            return result
        arrays = _arrays(in_shape, values)
        if type(arrays) is str:
            if ordinary is None:
                _warn(arrays, 2)
                ordinary = otherwise()
            return ordinary(*values)
        if all(a.ndim == 0 for a in arrays):
            numbers = iter([a.item() for a in arrays])
            return plain(*(_filled(shape, numbers) for shape in in_shape))
        return _on_arrays(program, arrays, out_shape, broadcast_constants)

    return _lambdifygenerated


def _describe(function, args, expr):
    from inspect import Parameter, Signature

    from sympy_bela.core import Expr

    names = [str(a) for a in ([args] if isinstance(args, Expr) else args)]
    if len(set(names)) < len(names) or not all(n.isidentifier() for n in names):
        names = [f"arg_{i}" for i in range(len(names))]
    try:
        parameters = [Parameter(n, Parameter.POSITIONAL_OR_KEYWORD) for n in names]
    except ValueError:  # a keyword of Python
        parameters = [
            Parameter(f"arg_{i}", Parameter.POSITIONAL_OR_KEYWORD)
            for i in range(len(names))
        ]
    function.__signature__ = Signature(parameters)
    text = str(expr)
    text = text if len(text) <= 75 else text[:75] + "..."
    function.__doc__ = (
        f"Created with lambdify, compiled by Bela.\n\nExpression:\n\n{text}"
    )


def _filled(shape, numbers):
    """The values from ``numbers`` in the form ``shape``."""
    if shape is None:
        return next(numbers)
    return [_filled(s, numbers) for s in shape]


def _arrays(shape, values):
    """The numbers of nested arguments as arrays of doubles, or why not."""
    try:
        import numpy as np
    except ImportError:
        return "an argument that isn't a machine number"
    arrays = []
    for form, value in zip(shape, values, strict=True):
        if form is not None:
            inner = _arrays(form, value)
            if type(inner) is str:
                return inner
            arrays += inner
            continue
        a = np.asarray(value)
        # A long double of eight bytes equals `float64` but is another type.
        if a.dtype.char == "d" and a.dtype.isnative and a.flags.aligned:
            pass
        elif (
            a.dtype.kind in "iub"
            and (a.size == 0 or -_EXACT <= a.min() and a.max() <= _EXACT)
            or a.dtype.kind == "f"
            and a.itemsize <= 8
        ):
            a = a.astype(np.float64)
        elif a.dtype.kind == "c" and a.itemsize <= 16:
            a = a.astype(np.complex128, copy=a.dtype.char != "D")
        else:
            kind = type(value).__name__ if a.ndim == 0 else f"array of {a.dtype}"
            return f"an argument beyond machine numbers ({kind})"
        arrays.append(a)
    return arrays


#: Up to here a double holds every integer.
_EXACT = 2**53


def _on_arrays(program, arrays, out_shape, broadcast_constants=False):
    import numpy as np

    complex = program.requires_complex or any(a.dtype.kind == "c" for a in arrays)
    shapes = {a.shape for a in arrays if a.ndim}
    shape = shapes.pop() if len(shapes) == 1 else np.broadcast_shapes(*shapes)
    columns = [
        a.reshape(-1)
        if a.ndim == 0 or a.shape == shape and a.flags.c_contiguous
        else np.broadcast_to(a, shape).flatten()
        for a in arrays
    ]
    used = program.dependencies()
    real = program.real_outputs([a.dtype.kind != "c" for a in arrays])
    points = math.prod(shape)
    out = np.empty((len(used), points), dtype="complex128" if complex else "float64")
    if points and len(used):
        program._batch(points, columns, list(out), complex)
    out = out.reshape((len(used), *shape))

    def number(k):
        """Result ``k`` in the shape of the arguments that it depends on."""
        value = out[k].real if complex and real[k] else out[k]
        if broadcast_constants and not used[k]:
            return value
        if all(arrays[j].shape != shape for j in used[k]):
            own = np.broadcast_shapes(*(arrays[j].shape for j in used[k]))
            if not points:
                return np.empty(own, dtype=value.dtype)
            value = value[(0,) * (len(shape) - len(own))]
            value = value[tuple(slice(0, n) for n in own)]
        return value.item() if value.ndim == 0 else value

    def build(form, start):
        if form is None:
            return number(start), start + 1
        if type(form) is str:
            rows, cols = map(int, form.split(","))
            stop = start + rows * cols
            value = out[start:stop].reshape((rows, cols, *shape))
            if complex and all(real[start:stop]):
                value = value.real
            return value, stop
        items = []
        for inner in form:
            item, start = build(inner, start)
            items.append(item)
        return type(form)(items), start

    return build(out_shape, 0)[0]


def compiled_function(args, expr):
    """Compile scalar expressions to an array-oriented callable.

    Native-endian aligned C-contiguous float64 and complex128 arrays are
    borrowed without copies. Scalars broadcast, as do compatible array
    shapes. A list or tuple of expressions returns a tuple of arrays; a
    single expression returns one array (including a 0-D array for scalars).
    As with NumPy's threaded kernels, do not mutate or resize input arrays
    (including through aliases) until the call returns.
    """
    from sympy_bela._engine_tools import compile_numeric
    from sympy_bela.core.symbol import Symbol

    args = (args,) if isinstance(args, Symbol) else tuple(args)
    multiple = isinstance(expr, (list, tuple))
    roots = tuple(expr) if multiple else (expr,)
    program = compile_numeric(args, roots)

    def evaluate(*values):
        import numpy as np

        if len(values) != len(args):
            raise TypeError(f"expected {len(args)} arguments, got {len(values)}")
        arrays = tuple(np.asarray(value) for value in values)
        complex = program.requires_complex or any(a.dtype.kind == "c" for a in arrays)
        dtype = np.dtype("complex128" if complex else "float64")
        normalized = []
        for a in arrays:
            if a.dtype not in (np.dtype("float64"), np.dtype("complex128")):
                if a.ndim != 0:
                    raise TypeError(
                        "expected native-endian float64 or complex128 arrays"
                    )
                a = np.asarray(a, dtype=dtype)
            if not a.flags.c_contiguous or not a.flags.aligned:
                raise ValueError("expected aligned C-contiguous arrays")
            normalized.append(a)
        shape = np.broadcast_shapes(*(a.shape for a in normalized))
        outputs = tuple(np.empty(shape, dtype=dtype) for _ in roots)
        if outputs and not any(d == 0 for d in shape):
            if all(a.shape == shape or a.ndim == 0 for a in normalized):
                program._batch(
                    outputs[0].size,
                    [a.reshape(-1) for a in normalized],
                    [o.reshape(-1) for o in outputs],
                    complex,
                )
            else:
                # A contiguous input, padded to the broadcast rank, is
                # contiguous in its last axis or repeats a length-one row.
                padded = [
                    a.reshape((1,) * (len(shape) - a.ndim) + a.shape)
                    for a in normalized
                ]
                for index in np.ndindex(shape[:-1]):
                    rows = [
                        a[
                            tuple(
                                0 if a.shape[j] == 1 else k for j, k in enumerate(index)
                            )
                        ]
                        for a in padded
                    ]
                    program._batch(
                        shape[-1], rows, [o[index] for o in outputs], complex
                    )
        return outputs if multiple else outputs[0]

    return evaluate


#: The compiled ``owens_t``, once it is needed.
_owens_t = None


def owens_t(h, a):
    """``scipy.special.owens_t``, which takes real numbers only, and for complex
    ones Bela's own."""
    import numpy as np
    from scipy import special

    if not (np.iscomplexobj(h) or np.iscomplexobj(a)):
        return special.owens_t(h, a)
    global _owens_t
    if _owens_t is None:
        import sympy_bela
        from sympy_bela.sympy import lambdify, symbols

        names = symbols("h a")
        _owens_t = lambdify(names, sympy_bela.owens_t(*names), modules="bela")
    return _owens_t(h, a)


def mpmath_owens_t(h, a):
    """Owen's T function with the numbers and the precision of mpmath."""
    import sympy_bela
    from mpmath import mp
    from sympy_bela.sympy import sympify

    value = sympy_bela.owens_t(sympify(mp.mpmathify(h)), sympify(mp.mpmathify(a)))
    return mp.mpmathify(value.evalf(mp.dps + 3))
