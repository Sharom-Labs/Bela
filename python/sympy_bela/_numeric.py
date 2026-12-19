"""The compiled numeric evaluator over NumPy buffers, used internally
(symbolic regression) until it gets a public ``numeric_function`` backend."""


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
