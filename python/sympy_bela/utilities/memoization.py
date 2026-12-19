"""SymPy's ``sympy.utilities.memoization``: memoizing decorators for
recurrences (Python plumbing)."""

from functools import wraps


def recurrence_memo(initial):
    """Memoize ``f(n, prev)`` of a recurrence whose first terms are the
    list ``initial`` (extended in place)."""
    cache = initial

    def decorator(f):
        @wraps(f)
        def g(n):
            for i in range(len(cache), n + 1):
                cache.append(f(i, cache))
            return cache[n] if n < len(cache) else cache[-1]

        g.cache_length = lambda: len(cache)
        g.fetch_item = lambda x: cache[x]
        return g

    return decorator


def assoc_recurrence_memo(base_seq):
    """Memoize ``f(i, j, prev)`` of an associated recurrence with
    ``f(i, 0) = base_seq(i)``."""
    cache = []

    def decorator(f):
        @wraps(f)
        def g(n, m):
            for i in range(len(cache), n + 1):
                row = [base_seq(i)]
                cache.append(row)
                for j in range(1, i + 1):
                    row.append(f(i, j, cache))
            return cache[n][m]

        return g

    return decorator
