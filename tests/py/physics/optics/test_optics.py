"""Optics (Gaussian optics, media, polarization, refraction, waves) match
SymPy: values, classes, printed forms and errors."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


def _o(m):
    return importlib.import_module(m.__name__ + ".physics.optics")


def _g(m):
    return importlib.import_module(m.__name__ + ".geometry")


def _ray(m):
    g = _g(m)
    return g.Ray3D(g.Point3D(-1, -1, 1), g.Point3D(0, 0, 0))


def _plane(m):
    g = _g(m)
    return g.Plane(g.Point3D(0, 0, 0), normal_vector=[0, 0, 1])


x, y, z = "x", "y", "z"

CASES = {
    "rtm_mul": lambda m, o: o.ThinLens(m.Symbol("f")) * o.FreeSpace(m.Symbol("d")),
    "rtm_ray": lambda m, o: (
        o.CurvedRefraction(1, 2, m.Symbol("n"))
        * o.GeometricRay(m.Symbol("h"), m.Symbol("a"))
    ),
    "rtm_matrix": lambda m, o: o.FreeSpace(3) * m.Matrix([[1, 2], [3, 4]]),
    "rtm_scalar": lambda m, o: o.FlatRefraction(1, 2) * 3,
    "rtm_from_matrix": lambda m, o: o.RayTransferMatrix(m.Matrix([[1, 0], [x, 1]])),
    "beam_mul": lambda m, o: o.ThinLens(2) * o.BeamParameter(m.Symbol("l"), 1, z_r=3),
    "beam_float": lambda m, o: o.FreeSpace(10) * o.BeamParameter(530e-9, 1, w=1e-3),
    "beam_props": lambda m, o: [
        getattr(o.BeamParameter(m.Symbol("l"), m.Symbol("z"), w=2, n=3), p)
        for p in (
            "q",
            "radius",
            "w",
            "w_0",
            "divergence",
            "gouy",
            "waist_approximation_limit",
            "n",
        )
    ],
    "beam_both": lambda m, o: o.BeamParameter(1, 2, z_r=m.Symbol("r"), w=4),
    "waist2rayleigh": lambda m, o: o.waist2rayleigh(m.Symbol("w"), 2, 3),
    "conj_ab": lambda m, o: [o.geometric_conj_ab(2, 3), o.geometric_conj_af(-m.oo, 3)],
    "gaussian_conj": lambda m, o: o.gaussian_conj(1, 2, 3),
    "conjugate_gauss": lambda m, o: o.conjugate_gauss_beams(1, 2, 3, f=4),
    "medium_vacuum": lambda m, o: o.Medium("m1"),
    "medium_n": lambda m, o: o.Medium("m", n=m.Symbol("k")),
    "medium_eps_n": lambda m, o: [
        (md, md.speed, md.refractive_index, md.intrinsic_impedance)
        for md in [o.Medium("m", m.Symbol("e"), n=2)]
    ],
    "medium_n_props": lambda m, o: [
        (md.speed, md.refractive_index, md.n) for md in [o.Medium("m", n=2)]
    ],
    "jones": lambda m, o: [
        o.jones_vector(m.Symbol(x), m.Symbol(y)),
        o.stokes_vector(m.Symbol(x), 1, m.Symbol(y)),
    ],
    "jones_2_stokes": lambda m, o: o.jones_2_stokes(o.jones_vector(m.pi / 3, m.pi / 5)),
    "retarders": lambda m, o: [
        o.phase_retarder(m.Symbol(x), m.Symbol(y)),
        o.quarter_wave_retarder(m.pi / 4),
        o.half_wave_retarder(m.Symbol(x)),
    ],
    "filters": lambda m, o: [
        o.transmissive_filter(m.Symbol(x)),
        o.reflective_filter(2),
        o.linear_polarizer(m.pi / 6),
    ],
    "mueller": lambda m, o: o.mueller_matrix(o.half_wave_retarder(0)),
    "pbs": lambda m, o: o.polarizing_beam_splitter(
        m.Symbol("T"), 1, 0, 0, m.Symbol("p")
    ),
    "refraction_ray": lambda m, o: o.refraction_angle(
        _ray(m), m.Symbol("a"), 2, plane=_plane(m)
    ),
    "refraction_vector": lambda m, o: o.refraction_angle(
        (1, 2, 3), 1, 2, normal=(0, 0, 1)
    ),
    "refraction_float": lambda m, o: o.refraction_angle(0.3, 1, 1.5),
    "deviation": lambda m, o: [
        o.deviation(0.3, 1, 1.5),
        o.deviation([1, 2, -3], 1, 2, normal=[0, 0, 1]),
    ],
    "deviation_geometry": lambda m, o: [
        o.deviation([1, 1, 1], 1, 2, normal=[0, 0, 1]),
        o.deviation(m.Matrix([1, 1, 1]), 1, 2, normal=m.Matrix([0, 0, 1])),
        o.deviation(
            _g(m).Ray3D(_g(m).Point3D(0, 0, 0), _g(m).Point3D(1, 1, 1)),
            1,
            2,
            normal=[0, 0, 1],
        ),
        o.deviation([1, 1, 1], 1, 2, plane=_plane(m)),
        o.deviation([1, 1, 1], 3, 1, normal=[0, 0, 1]),
    ],
    "fresnel": lambda m, o: o.fresnel_coefficients(0.7, 1.5, 1),
    "angles": lambda m, o: [o.brewster_angle(1, m.Symbol("n")), o.critical_angle(2, 1)],
    "lens_makers": lambda m, o: [
        o.lens_makers_formula(m.Symbol("a"), 1, 3, 7),
        o.lens_makers_formula(2, 1, m.Symbol("r"), 4, d=1),
        o.lens_makers_formula(2, 2, 1, 1),
    ],
    "mirror_lens": lambda m, o: [
        o.mirror_formula(u=2, v=3),
        o.lens_formula(focal_length=2, v=m.oo),
        o.lens_formula(focal_length=m.oo, u=m.oo),
    ],
    "misc": lambda m, o: [
        o.hyperfocal_distance(1, 2, 3),
        o.transverse_magnification(3, 6),
    ],
    "twave": lambda m, o: [
        o.TWave(m.Symbol("A"), 2, m.Symbol("p")),
        o.TWave(1, time_period=m.Symbol("T")),
    ],
    "twave_ops": lambda m, o: [
        str(w)
        for w in (
            o.TWave(1, 2, 3) + o.TWave(4, 2, 5),
            3 * o.TWave(1, 2),
            -o.TWave(1, 2),
            o.TWave(1, 2) - o.TWave(1, 2, 1),
        )
    ],
    "twave_rewrite": lambda m, o: [
        o.TWave(m.Symbol("A"), m.Symbol("f")).rewrite(f)
        for f in (m.sin, m.cos, m.exp, "pde")
    ],
    "twave_props": lambda m, o: [
        getattr(o.TWave(m.Symbol("A"), m.Symbol("f")), p)
        for p in (
            "wavelength",
            "speed",
            "angular_velocity",
            "wavenumber",
            "time_period",
        )
    ],
}


def _outcome(m, f):
    try:
        v = f(m, _o(m))
    except Exception as e:  # noqa: BLE001 - every error is compared
        return "ERR", type(e).__name__, str(e)
    vals = v if isinstance(v, (list, tuple)) else [v]
    return type(v).__name__, [(type(a).__name__, m.srepr(a), str(a)) for a in vals]


@pytest.mark.parametrize("case", sorted(CASES))
def test_optics_matches_sympy(case):
    assert _outcome(sympy_bela, CASES[case]) == _outcome(sympy, CASES[case])


ERRORS = {
    "rtm_args": lambda m, o: o.RayTransferMatrix(1, 2),
    "ray_args": lambda m, o: o.GeometricRay(1, 2, 3),
    "beam_none": lambda m, o: o.BeamParameter(1, 2),
    "conjugate_kwargs": lambda m, o: o.conjugate_gauss_beams(1, 2, 3, f=1, s_in=2),
    "conjugate_dist": lambda m, o: o.conjugate_gauss_beams(1, 2, 3, dist=1),
    "conjugate_none": lambda m, o: o.conjugate_gauss_beams(1, 2, 3, q=1),
    "medium_all": lambda m, o: o.Medium("m", 1, 2, 3),
    "medium_under": lambda m, o: o.Medium("m", 1),
    "medium_n_eps": lambda m, o: o.Medium("m", n=2).permittivity,
    "critical": lambda m, o: o.critical_angle(1, 2),
    "refraction_range": lambda m, o: o.refraction_angle(2.0, 1, 2),
    "refraction_tir": lambda m, o: o.refraction_angle(1.2, 2, 1),
    "refraction_normal_angle": lambda m, o: o.refraction_angle(
        0.5, 1, 2, normal=[0, 0, 1]
    ),
    "refraction_both": lambda m, o: o.refraction_angle(
        _ray(m), 1, 2, [0, 0, 1], _plane(m)
    ),
    "refraction_incident": lambda m, o: o.refraction_angle(
        o.Medium("m"), 1, 2, [0, 0, 1]
    ),
    "refraction_plane": lambda m, o: o.refraction_angle(
        _ray(m), 1, 2, None, m.Matrix([1])
    ),
    "refraction_normal": lambda m, o: o.refraction_angle(_ray(m), 1, 2, m.Symbol(x)),
    "deviation_negative": lambda m, o: o.deviation(-0.2, 1.2, 1.5),
    "fresnel_range": lambda m, o: o.fresnel_coefficients(2, 1, 2),
    "mirror_three": lambda m, o: o.mirror_formula(1, 2, 3),
    "twave_needs": lambda m, o: o.TWave(1),
    "twave_consistent": lambda m, o: o.TWave(1, 2, 0, 3),
    "twave_add": lambda m, o: o.TWave(1, 2) + 1,
    "twave_mul": lambda m, o: o.TWave(1, 2) * m.Symbol(x),
    "twave_freq": lambda m, o: o.TWave(1, 2) + o.TWave(1, 3),
}


@pytest.mark.parametrize("case", sorted(ERRORS))
def test_optics_errors_match_sympy(case):
    assert _outcome(sympy_bela, ERRORS[case]) == _outcome(sympy, ERRORS[case])


def test_optics_classes():
    def run(m):
        o = _o(m)
        mr = importlib.import_module(m.__name__ + ".physics.optics.medium")
        return [
            type(o.FreeSpace(1) * o.FreeSpace(2)).__name__,
            type(o.Medium("m", n=2)) is mr.MediumN,
            type(o.Medium("m")) is mr.MediumPP,
            o.Medium("a") == o.Medium("a"),
            o.Medium("a") == o.Medium("b"),
            type(o.mueller_matrix(o.linear_polarizer(0))).__name__,
            type(o.jones_vector(0, 0)).__name__,
            o.FreeSpace(m.Symbol("d")).B,
            o.GeometricRay(1, 2).angle,
        ]

    assert run(sympy_bela) == run(sympy)
