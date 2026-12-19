"""Prime range streams share bounded native storage with the C API."""

import itertools

import pytest
import sympy as sp
import sympy_bela.sympy as sr


@pytest.mark.parametrize(
    "args",
    [
        ("20",),
        ("-10", "20"),
        ("Rational(5,2)", "Rational(13,2)"),
        ("Float('2.5')", "Float('7.5')"),
        ("oo",),
        ("-oo", "20"),
        ("oo", "20"),
        ("2", "10**100"),
        ("10**30", "10**30+300"),
        ("True", "10"),
        ("True", "20"),
        ("False", "Rational(13,2)"),
        ("-1", "False"),
        ("true", "10"),
        ("None",),
        ("nan", "10"),
    ],
)
def test_stream_results_types_and_errors(args):
    results = []
    for module in (sp, sr):
        saved = module.sieve._list[:]
        module.sieve._reset(prime=True)
        try:
            iterator = module.primerange(*(eval(arg, vars(module)) for arg in args))
            assert type(iterator).__name__ == "generator"
            assert iter(iterator) is iterator
            values = []
            for _ in range(25):
                try:
                    value = next(iterator)
                    assert type(value) is int
                    values.append(value)
                except StopIteration:
                    values.append("exhausted")
                    break
                except Exception as error:  # noqa: BLE001 - oracle comparison
                    values.append((type(error).__name__, str(error)))
            results.append(values)
            iterator.close()
        finally:
            module.sieve._list = saved
    assert results[0] == results[1]


def test_early_close_and_shared_generator_cursor():
    for module in (sp, sr):
        iterator = module.primerange(2, 10**100)
        alias = iter(iterator)
        assert next(iterator) == 2
        assert next(alias) == 3
        assert list(itertools.islice(iterator, 3)) == [5, 7, 11]
        iterator.close()
        assert list(alias) == []
