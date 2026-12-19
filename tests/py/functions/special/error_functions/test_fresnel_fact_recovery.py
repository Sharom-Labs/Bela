"""Failed numeric assumption queries must not cache an unknown result."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("function", ["fresnels", "fresnelc"])
def test_failed_facts_are_retried(function):
    def run(module):
        value = getattr(module, function)(module.nan)
        results = []
        for _ in range(3):
            for operation in (
                lambda: value.is_extended_real,
                lambda: module.cos(value),
                lambda: 0 * value,
            ):
                try:
                    results.append(module.srepr(operation()))
                except Exception as error:  # noqa: BLE001 - compare the error
                    results.append((type(error).__name__, str(error)))
        assert module.sin(module.pi) == 0
        assert module.cos(module.pi) == -1
        return results

    assert run(sympy_bela) == run(sympy)
