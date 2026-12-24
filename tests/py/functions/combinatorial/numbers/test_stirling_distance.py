"""Partitions into sets whose elements are a distance apart."""

from sympy_bela.sympy.functions.combinatorial.numbers import stirling


def test_stirling_with_distance():
    def count(n, k, d):
        # Partitions of range(n) into k sets, elements of a set at least d apart.
        def place(i, sets):
            if i == n:
                return len(sets) == k
            total = 0
            for j, last in enumerate(sets):
                if i - last >= d:
                    total += place(i + 1, sets[:j] + (i,) + sets[j + 1 :])
            return total + place(i + 1, (*sets, i))

        return int(place(0, ()))

    for d in (1, 2, 3):
        for n in range(8):
            for k in range(n + 1):
                assert stirling(n, k, d=d) == count(n, k, d), (n, k, d)
