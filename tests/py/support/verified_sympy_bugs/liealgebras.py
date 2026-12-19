"""Independent exact matrix certificate for the reviewed G2 reduction bug."""


def corrected_g2_element_order(word, expected, normalize):
    """Bug 30: pin the lost initial reduction; certify with exact matrices."""
    if expected[0] != "ok":
        return expected
    import math

    import sympy as sp
    from sympy.liealgebras.weyl_group import WeylGroup

    letters = list(word)[1::3]
    if any(letter not in ("1", "2") for letter in letters):
        return expected
    group = WeylGroup("G2")
    reduced = group.delete_doubles(letters)
    if reduced == letters or group.delete_doubles(reduced) != reduced:
        return expected

    def counted(length):
        """PRIVATE_FUNCTIONS: independently counted reduced G2 word order."""
        if length % 2:
            return 2
        if not length:
            return 1
        pairs = length // 2
        return ((6 * pairs) / math.gcd(pairs, 6)) / pairs

    old = counted(len(letters))
    fixed = counted(len(reduced))
    if old == fixed:
        return expected
    assert expected == ("ok", normalize(old)), "upstream bug 30 changed"
    matrix = group.matrix_form(word)
    power = sp.eye(3)
    for order in range(1, 13):
        power *= matrix
        if power == sp.eye(3):
            assert order == fixed, "G2 correction lacks an exact matrix certificate"
            break
    else:
        raise AssertionError("G2 exact order exceeded the finite group bound")
    return "ok", normalize(fixed)
