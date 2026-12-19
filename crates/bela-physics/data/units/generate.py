"""Generate the exact standard-unit catalogue from local SymPy 1.14.0."""

import re
from pathlib import Path

import sympy as s
from sympy.physics import units as u
from sympy.physics.units.systems import MKS, MKSA, SI
from sympy.physics.units.systems.cgs import cgs_gauss

HERE = Path(__file__).resolve().parent
EXACT = {
    "speed_of_light": "speed of light in vacuum",
    "planck": "Planck constant",
    "elementary_charge": "elementary charge",
    "boltzmann_constant": "Boltzmann constant",
    "avogadro_constant": "Avogadro constant",
    "electronvolt": "elementary charge",
}


def catalog():
    assert s.__version__ == "1.14.0"
    codata = {}
    for line in (HERE.parent / "codata/2022.tsv").read_text().splitlines():
        name, val, _, _, exact, _, truncated = line.split("\t")
        if exact == "1" and truncated == "0":
            codata[name] = s.Rational(val)
    ks = {name: q for name, q in vars(u).items() if isinstance(q, u.Quantity)}
    for system in (SI, MKS, MKSA, cgs_gauss):
        dimsys = system.get_dimension_system()
        for alias, q in sorted(ks.items()):
            if not re.fullmatch(r"[^\s*/^()]{1,80}", alias):
                continue
            dimension = dimsys.get_dimensional_dependencies(
                system.get_quantity_dimension(q)
            )
            ds = {str(k.name): v for k, v in dimension.items()}
            axes = {str(k.name) for k in dimsys.base_dims}
            if not ds.keys() <= axes or not all(v.is_Rational for v in ds.values()):
                continue
            scale = system.get_quantity_scale_factor(q)
            if system is cgs_gauss:
                name = str(q.name)
                c = codata[EXACT["speed_of_light"]]
                charge = 10 * c  # statC per C
                potential = s.Integer(10**7) / charge  # erg per J, divided by statC per C
                if name == "volt":
                    # The SymPy-dialect catalogue models this as magnetic field.
                    # In the exact chart, potential is energy per charge.
                    ds = {"length": s.S.Half, "mass": s.S.Half, "time": -s.S.One}
                    scale = potential
                elif name == "siemens":
                    scale = charge / potential
                else:
                    scale = s.simplify(scale * 100 ** ds.get("length", s.S.Zero))
            elif system is SI and str(q.name) in EXACT:
                # SymPy uses grams internally. SI/CODATA uses kilograms.
                scale = codata[EXACT[str(q.name)]] * 1000 ** ds.get("mass", s.S.Zero)
            if scale.is_Rational and scale > 0:
                yield "\t".join(
                    [
                        system.name,
                        alias,
                        str(scale),
                        ",".join(f"{k}:{v}" for k, v in sorted(ds.items())) or "-",
                    ]
                )


if __name__ == "__main__":
    rows = list(catalog())
    # Gaussian units defined directly in the gram-centimeter-second chart.
    for name, dim in {
        "gauss": "length:-1/2,mass:1/2,time:-1",
        "maxwell": "length:3/2,mass:1/2,time:-1",
        "statcoulomb": "length:3/2,mass:1/2,time:-1",
        "statampere": "length:3/2,mass:1/2,time:-2",
        "statvolt": "length:1/2,mass:1/2,time:-1",
    }.items():
        rows.append(f"cgs_gauss\t{name}\t1\t{dim}")
    (HERE / "standard.tsv").write_text(
        "\n".join(rows) + "\n", encoding="utf-8", newline="\n"
    )
