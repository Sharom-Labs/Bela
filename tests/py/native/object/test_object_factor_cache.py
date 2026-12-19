"""FactorCache.add and item assignment, side by side with live SymPy."""

import sympy.ntheory.factor_ as reference
import sympy_bela.sympy.ntheory.factor_ as ours


def observe(m, script):
    try:
        return ("ok", script(m))
    except Exception as e:  # noqa: BLE001 - the exception is the observation
        return (type(e).__name__, str(e))


def same(script):
    assert observe(ours, script) == observe(reference, script)


def test_add_sorts_a_one_shot_iterable_once():
    # C1: a generator of int subclasses is sorted by Python, once.
    def script(m):
        class P(int):
            pass

        fc = m.FactorCache()
        fc.add(9, (P(3) for _ in range(1)))
        return sorted((n, fc[n]) for n in fc)

    same(script)


def test_add_iterates_a_custom_iterable_once():
    def script(m):
        class Twice:
            def __iter__(self):
                return iter([5, 3])

        fc = m.FactorCache()
        fc.add(15, Twice())
        return sorted((n, fc[n]) for n in fc)

    same(script)


def test_bool_check_uses_the_bool_type_not_its_name():
    # C2: a class merely named "bool" is an integer like any other.
    def script(m):
        P = type("bool", (int,), {})
        fc = m.FactorCache()
        fc[15] = P(3)
        r = [fc[15]]
        try:
            fc[15] = True
        except ValueError as e:
            r.append(str(e))
        return r

    same(script)
