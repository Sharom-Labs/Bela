"""Optional dependency imports against live 1.14, without optional installs."""

import importlib
import sys
import types
import warnings

import pytest


def observe(root, name, **kwargs):
    tools = importlib.import_module(root + ".external.importtools")
    with warnings.catch_warnings(record=True) as seen:
        warnings.simplefilter("always")
        try:
            result = tools.import_module(name, **kwargs)
            value = None if result is None else result.__name__
        except Exception as error:  # noqa: BLE001 - compare the exact contract
            value = (type(error).__name__, str(error))
    return value, [(type(item.message).__name__, str(item.message)) for item in seen]


@pytest.fixture
def optional_package(monkeypatch):
    package = types.ModuleType("bela_optional_test")
    package.__version__ = "2.4.1"
    package.version = lambda prefix="": prefix + "2.4.1"
    monkeypatch.setitem(sys.modules, package.__name__, package)
    return package


def test_public_signatures_and_docstrings():
    import inspect

    native = importlib.import_module("sympy_bela.sympy.external.importtools")
    reference = importlib.import_module("sympy.external.importtools")
    for name in ("import_module", "version_tuple"):
        ours, theirs = getattr(native, name), getattr(reference, name)
        assert ours.__name__ == theirs.__name__
        assert str(inspect.signature(ours)) == str(inspect.signature(theirs))
        assert ours.__doc__ == theirs.__doc__
        assert ours.__module__ == "sympy_bela.external.importtools"


def test_canonical_import_identity():
    package = importlib.import_module("sympy_bela.sympy.external")
    tools = importlib.import_module("sympy_bela.sympy.external.importtools")
    assert package.import_module("sys") is sys
    assert tools.import_module("sys") is sys


@pytest.mark.parametrize(
    "kwargs",
    [
        {},
        {"min_module_version": "2.4.1"},
        {"min_module_version": "2.4"},
        {"min_module_version": "2.5"},
        {"min_module_version": "3", "warn_old_version": False},
        {"min_module_version": "3", "warn_old_version": True},
        {"min_module_version": "2.4rc1"},
        {
            "min_module_version": "2.4.1",
            "module_version_attr": "version",
            "module_version_attr_call_args": (),
        },
        {
            "min_module_version": "2.4.1",
            "module_version_attr": "version",
            "module_version_attr_call_args": ("",),
        },
        {"min_module_version": "3", "module_version_attr": "missing"},
        {"min_module_version": "3", "module_version_attr": "version"},
        {"min_python_version": (999, 0)},
        {"min_python_version": (999, 0), "warn_old_version": False},
        {"min_python_version": (3, 0)},
        {"min_module_version": (2, 4)},
    ],
)
def test_version_checks(optional_package, kwargs):
    expected = observe("sympy", optional_package.__name__, **kwargs)
    assert observe("sympy_bela", optional_package.__name__, **kwargs) == expected


@pytest.mark.parametrize("warn", [None, False, True])
def test_missing_module_warnings(warn):
    name = "bela_intentionally_missing_optional_dependency_82317"
    kwargs = {"warn_not_installed": warn}
    expected = observe("sympy", name, **kwargs)
    assert observe("sympy_bela", name, **kwargs) == expected


@pytest.mark.parametrize("flag", [False, True])
@pytest.mark.parametrize("which", ["WARN_NOT_INSTALLED", "WARN_OLD_VERSION"])
def test_global_warning_overrides(optional_package, monkeypatch, flag, which):
    name = (
        optional_package.__name__
        if which == "WARN_OLD_VERSION"
        else "bela_missing_82317"
    )
    kwargs = {"min_module_version": "3"} if which == "WARN_OLD_VERSION" else {}
    kwargs[
        "warn_old_version" if which == "WARN_OLD_VERSION" else "warn_not_installed"
    ] = not flag
    for root in ("sympy", "sympy_bela"):
        monkeypatch.setattr(
            importlib.import_module(root + ".external.importtools"), which, flag
        )
    assert observe("sympy_bela", name, **kwargs) == observe("sympy", name, **kwargs)


@pytest.mark.parametrize("kwargs", [{}, {"import_kwargs": {"fromlist": ["path"]}}])
def test_dotted_import_semantics(kwargs):
    assert observe("sympy_bela", "xml.etree", **kwargs) == observe(
        "sympy", "xml.etree", **kwargs
    )


@pytest.mark.parametrize(
    "version",
    ["", "1.2.3", "2.4rc1", "1.0+dev-3", "ABC.12x", "1..2", "１２.٣", "1." + "9" * 90],
)
def test_version_tuple(version):
    reference = importlib.import_module("sympy.external.importtools")
    native = importlib.import_module("sympy_bela.sympy.external.importtools")
    assert native.version_tuple(version) == reference.version_tuple(version)


@pytest.mark.parametrize("caught", [False, True])
def test_additional_import_errors(monkeypatch, caught):
    import builtins

    original = builtins.__import__

    def importer(name, *args, **kwargs):
        if name == "bela_broken_optional":
            raise RuntimeError("optional module failed")
        return original(name, *args, **kwargs)

    monkeypatch.setattr(builtins, "__import__", importer)
    kwargs = {"catch": (RuntimeError,) if caught else (), "warn_not_installed": True}
    assert observe("sympy_bela", "bela_broken_optional", **kwargs) == observe(
        "sympy", "bela_broken_optional", **kwargs
    )


@pytest.mark.parametrize("args", [[], [""], 1])
def test_version_callable_argument_expansion(optional_package, args):
    kwargs = {
        "min_module_version": "2.4.1",
        "module_version_attr": "version",
        "module_version_attr_call_args": args,
    }
    assert observe("sympy_bela", optional_package.__name__, **kwargs) == observe(
        "sympy", optional_package.__name__, **kwargs
    )


@pytest.mark.parametrize(
    "kwargs",
    [
        None,
        [],
        {"unexpected": 1},
        {1: "value"},
        types.MappingProxyType({"fromlist": ["path"]}),
    ],
)
def test_import_keyword_expansion(kwargs):
    assert observe("sympy_bela", "xml.etree", import_kwargs=kwargs) == observe(
        "sympy", "xml.etree", import_kwargs=kwargs
    )


def test_python_version_check_precedes_import(monkeypatch):
    import builtins

    original = builtins.__import__
    attempted = []

    def importer(name, *args, **kwargs):
        if name == "bela_preflight_test":
            attempted.append(name)
            raise RuntimeError("must not import")
        return original(name, *args, **kwargs)

    monkeypatch.setattr(builtins, "__import__", importer)
    assert observe(
        "sympy_bela", "bela_preflight_test", min_python_version=(999,)
    ) == observe("sympy", "bela_preflight_test", min_python_version=(999,))
    assert attempted == []


def test_warning_points_to_user_call_site():
    tools = importlib.import_module("sympy_bela.sympy.external.importtools")
    with warnings.catch_warnings(record=True) as seen:
        warnings.simplefilter("always")
        tools.import_module("bela_missing_warning_site", warn_not_installed=True)
    assert len(seen) == 1
    assert seen[0].filename == __file__


@pytest.mark.parametrize("debug", ["False", "True", "invalid"])
def test_debug_environment_initialization(debug):
    import json
    import os
    import subprocess

    script = """
import importlib, json, sys
try:
    tools = importlib.import_module(sys.argv[1] + '.external.importtools')
    value = [tools.WARN_NOT_INSTALLED, tools.WARN_OLD_VERSION]
except Exception as error:
    value = [type(error).__name__, str(error)]
print(json.dumps(value))
"""
    results = []
    for root in ("sympy", "sympy_bela"):
        run = subprocess.run(
            [sys.executable, "-c", script, root],
            env=dict(os.environ, SYMPY_DEBUG=debug),
            capture_output=True,
            text=True,
            check=True,
        )
        results.append(json.loads(run.stdout.splitlines()[-1]))
    assert results[1] == results[0]
