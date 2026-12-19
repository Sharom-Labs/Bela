"""Exact shared signatures at the reference's public integral paths."""

import importlib
import inspect

import pytest


@pytest.mark.parametrize(
    "path",
    [
        "sympy.integrals.transforms.mellin_transform",
        "sympy.integrals.transforms.inverse_mellin_transform",
        "sympy.integrals.transforms.fourier_transform",
        "sympy.integrals.transforms.inverse_fourier_transform",
        "sympy.integrals.transforms.sine_transform",
        "sympy.integrals.transforms.inverse_sine_transform",
        "sympy.integrals.transforms.cosine_transform",
        "sympy.integrals.transforms.inverse_cosine_transform",
        "sympy.integrals.transforms.hankel_transform",
        "sympy.integrals.transforms.inverse_hankel_transform",
        "sympy.integrals.transforms.IntegralTransform.doit",
        "sympy.integrals.transforms.HankelTypeTransform.doit",
        "sympy.integrals.laplace.laplace_transform",
        "sympy.integrals.laplace.inverse_laplace_transform",
        "sympy.integrals.laplace.LaplaceTransform.doit",
        "sympy.integrals.laplace.InverseLaplaceTransform.doit",
        "sympy.integrals.laplace.expand_dirac_delta",
        "sympy.integrals.integrals.Integral.transform",
        "sympy.integrals.integrals.Integral.principal_value",
        "sympy.integrals.integrals.Integral.as_sum",
        "sympy.integrals.integrals.line_integrate",
        "sympy.integrals.manualintegrate.find_substitutions",
        "sympy.integrals.manualintegrate.manual_subs",
        "sympy.integrals.manualintegrate.manual_diff",
        "sympy.integrals.heurisch.components",
        "sympy.integrals.heurisch.heurisch",
        "sympy.integrals.heurisch.heurisch_wrapper",
        "sympy.integrals.deltafunctions.change_mul",
        "sympy.integrals.deltafunctions.deltaintegrate",
        "sympy.integrals.singularityfunctions.singularityintegrate",
        "sympy.integrals.trigonometry.trigintegrate",
        "sympy.integrals.rationaltools.ratint",
        "sympy.integrals.rationaltools.ratint_ratpart",
        "sympy.integrals.rationaltools.ratint_logpart",
        "sympy.integrals.rationaltools.log_to_atan",
        "sympy.integrals.rationaltools.log_to_real",
        "sympy.integrals.meijerint.meijerint_definite",
        "sympy.integrals.meijerint.meijerint_indefinite",
        "sympy.integrals.meijerint.meijerint_inversion",
        "sympy.integrals.intpoly.polytope_integrate",
        "sympy.integrals.intpoly.decompose",
        "sympy.integrals.intpoly.hyperplane_parameters",
        "sympy.integrals.intpoly.is_vertex",
        "sympy.integrals.intpoly.best_origin",
        "sympy.integrals.intpoly.integration_reduction",
        "sympy.integrals.intpoly.lineseg_integrate",
        "sympy.integrals.intpoly.main_integrate",
        "sympy.integrals.intpoly.main_integrate3d",
        "sympy.integrals.intpoly.norm",
        "sympy.integrals.intpoly.distance_to_side",
        "sympy.integrals.intpoly.polygon_integrate",
        "sympy.integrals.intpoly.gradient_terms",
        "sympy.integrals.intpoly.intersection",
        "sympy.integrals.intpoly.point_sort",
        "sympy.integrals.intpoly.left_integral2D",
        "sympy.integrals.intpoly.left_integral3D",
        "sympy.integrals.intpoly.cross_product",
        "sympy.integrals.intpoly.strip",
        "sympy.integrals.intpoly.integration_reduction_dynamic",
    ],
)
def test_shared_function_signature(path):
    def resolve(package):
        parts = path.split(".")
        obj = importlib.import_module(package + "." + ".".join(parts[1:3]))
        for part in parts[3:]:
            obj = getattr(obj, part)
        return obj

    def shape(fn):
        return [
            (p.name, p.kind, p.default)
            for p in inspect.signature(fn).parameters.values()
        ]

    assert shape(resolve("sympy_bela")) == shape(resolve("sympy"))
