"""Dense conversion retains nesting and each coefficient's domain."""

import pytest
import sympy.polys.densetools as sp_dense
import sympy.polys.domains as sp_domains
import sympy_bela.sympy.polys.densetools as rs_dense
import sympy_bela.sympy.polys.domains as rs_domains


@pytest.mark.parametrize("name", ["ZZ", "QQ", "GF"])
@pytest.mark.parametrize("order", [0, 1, 2, 4])
def test_dmp_diff_nested_domain_elements(name, order):
    def run(domains, dense):
        domain = domains.GF(23) if name == "GF" else getattr(domains, name)
        source = [[[domain(3), domain(-2)], []], [[domain(4)]], [[]]]
        result = dense.dmp_diff(source, order, 2, domain)

        def values(poly, level):
            if level:
                return [values(p, level - 1) for p in poly]
            assert all(domain.of_type(c) for c in poly)
            return [str(domain.to_sympy(c)) for c in poly]

        return values(result, 2)

    assert run(rs_domains, rs_dense) == run(sp_domains, sp_dense)
