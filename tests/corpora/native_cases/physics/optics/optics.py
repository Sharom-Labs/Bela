"""Physics reference cases shared by both native adapters."""

from _native_case_types import E, M

CASES = [
    ("waist2rayleigh", [E("w"), E("wavelen")], {}),
    ("rayleigh2waist", [E("z_r"), E("wavelen")], {}),
    ("mirror_formula", [], {"focal_length": E("f"), "u": E("u")}),
    ("mirror_formula", [], {"focal_length": E("f"), "v": E("v")}),
    ("mirror_formula", [], {"u": E("u"), "v": E("v")}),
    ("lens_formula", [], {"focal_length": E("f"), "u": E("u")}),
    ("lens_formula", [], {"focal_length": E("f"), "v": E("v")}),
    ("lens_formula", [], {"u": E("u"), "v": E("v")}),
    ("transverse_magnification", [30, 15], {}),
]
CASES += [
    ("jones_vector", [E("pi/4"), 0], {}),
    ("stokes_vector", [E("pi/4"), 0], {}),
    ("stokes_vector", [0, 0, E("1/2"), 2], {}),
    ("jones_2_stokes", [M("((1,),(I,))")], {}),
    ("linear_polarizer", [], {}),
    ("linear_polarizer", [E("pi/4")], {}),
    ("phase_retarder", [], {}),
    ("phase_retarder", [E("pi/4"), E("pi/2")], {}),
    ("half_wave_retarder", [0], {}),
    ("quarter_wave_retarder", [E("pi/4")], {}),
    ("transmissive_filter", [E("1/2")], {}),
    ("reflective_filter", [E("1/2")], {}),
    ("mueller_matrix", [M("((1,0),(0,1))")], {}),
    ("polarizing_beam_splitter", [], {}),
    ("gaussian_conj", [E("s"), E("z"), E("f")], {}),
    ("conjugate_gauss_beams", [E("l"), E("w"), E("2*w")], {"f": E("f")}),
    ("hyperfocal_distance", [E("f"), E("aperture"), E("c")], {}),
    ("mirror_formula", [], {}),
    ("lens_formula", [1, 2, 3], {}),
    ("conjugate_gauss_beams", [1, 2, 3], {}),
    ("conjugate_gauss_beams", [1, 2, 3], {"s_in": 1}),
    ("conjugate_gauss_beams", [1, 2, 3], {"unknown": 1}),
]
