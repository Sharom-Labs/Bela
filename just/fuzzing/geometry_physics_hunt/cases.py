"""Replay inputs for geometry, vector calculus, units and statics."""

from dataclasses import dataclass
from importlib import import_module
from random import Random


@dataclass
class Case:
    op: str
    args: list

    def produce(self, m):
        group, op = self.op.split(":")

        def mod(name):
            return import_module(m.__name__ + "." + name)

        a, b, c, d = self.args
        if group == "geo":
            g = mod("geometry")
            P, L, S, T, Q = g.Point, g.Line, g.Segment, g.Point3D, g.Polygon
            rect = [(0, 0), (a, 0), (a, b), (0, b)]
            if op == "hull":
                v = g.convex_hull(
                    *[P(*p) for p in [*rect, (a // 2, b // 2), (0, b // 2), (a, 0)]]
                )
                return m.Tuple(*[m.Tuple(*p.args) for p in v.vertices])
            if op in ("area", "centroid", "moments"):
                pts = [(x + c, y + d) for x, y in rect]
                poly = Q(*(pts if c % 2 else pts[::-1]))
                if op == "area":
                    return poly.area
                if op == "centroid":
                    return m.Tuple(*poly.centroid.args)
                return m.Tuple(*poly.second_moment_of_area())
            if op in ("concave", "concave_polygon"):
                return m.sympify(
                    Q(
                        (0, 0),
                        (6 * a, 0),
                        (6 * a, 6 * a),
                        (4 * a, 6 * a),
                        (4 * a, 2 * a),
                        (2 * a, 2 * a),
                        (2 * a, 6 * a),
                        (0, 6 * a),
                    ).encloses(
                        S((a, 3 * a), (5 * a, 3 * a))
                        if op == "concave"
                        else Q((a, 3 * a), (5 * a, 3 * a), (a, 4 * a))
                    )
                )
            if op == "line_cross":
                pts = L((0, 0), (a, b)).intersection(L((0, b), (a, 0)))
                return m.Tuple(*(m.Tuple(*p.args) for p in pts))
            if op == "segment_distance":
                return S((0, 0), (a, 0)).distance(P(c, b)) ** 2
            if op == "polygon_encloses":
                return m.sympify(Q(*rect).encloses_point(P(c, d)))
            if op in (
                "circle_inside",
                "circle_intersection",
                "ellipse_inside",
                "ellipse_tangent",
            ):
                obj = (
                    g.Circle(P(c, d), a)
                    if op.startswith("circle")
                    else g.Ellipse(P(0, 0), a, b)
                )
                if op == "circle_inside":
                    return m.sympify(obj.encloses_point(P(c + b, d)))
                if op == "ellipse_inside":
                    return m.sympify(obj.encloses_point(P(c, d)))
                if op == "circle_intersection":
                    return m.Tuple(
                        *(
                            m.Tuple(*p.args)
                            for p in obj.intersection(L((c, d), (c + 1, d)))
                        )
                    )
                p = P(m.Rational(3 * a, 5), m.Rational(4 * b, 5))
                return m.Tuple(
                    *(m.Tuple(*line.coefficients) for line in obj.tangent_lines(p))
                )
            if op in (
                "plane_hit",
                "plane_distance",
                "plane_parallel",
                "line3d_distance",
                "plane_contains",
            ):
                plane = g.Plane(T(0, 0, b), normal_vector=(1, 2, 2))
                line = g.Line3D(T(a, 0, 0), T(a, 0, 1))
                if op == "plane_hit":
                    return m.Tuple(
                        *(m.Tuple(*p.args) for p in plane.intersection(line))
                    )
                if op == "plane_distance":
                    return plane.distance(T(c, d, a)) ** 2
                if op == "plane_parallel":
                    return m.sympify(
                        plane.is_parallel(g.Line3D(T(0, 0, 0), T(2, -1, 0)))
                    )
                if op == "plane_contains":
                    return m.sympify(T(2 * (b - a), 0, a) in plane)
                return line.distance(T(c, d, b)) ** 2
        if group == "vector":
            v = mod("vector")
            kind, task = op.split("_", 1)
            N = v.CoordSys3D("N", transformation=kind)
            x, y, z = N.base_scalars()
            i, j, k = N.base_vectors()
            if kind == "cartesian":
                f = a * x * y + b * y * z + c * x * x
                F = a * y * z * i + b * x * z * j + c * x * y * k
            else:
                f = a * x * x + b * x * x * x
                F = (a * x + b * x * x) * i + c * x * j + d * x * k
            point = {x: m.Integer(2), y: m.pi / 2, z: m.Integer(3)}

            def calc(result):
                if hasattr(result, "to_matrix"):
                    return m.Tuple(*(val.subs(point) for val in result.to_matrix(N)))
                return result.subs(point)

            if task == "gradient":
                return calc(v.gradient(f))
            if task == "divergence":
                return calc(v.divergence(F))
            if task == "curl":
                return calc(v.curl(F))
            if task == "laplacian":
                return calc(v.laplacian(f))
            if task == "divcurl":
                return calc(v.divergence(v.curl(F)))
            if task == "curlgrad":
                return calc(v.curl(v.gradient(f)))
            if task == "transform":
                return m.Tuple(
                    *[val.subs(point) for val in N.transformation_to_parent()]
                )
            if task == "potential":
                return calc(v.gradient(v.scalar_potential(v.gradient(f), N)))
            if task == "conservative":
                return m.sympify(v.is_conservative(v.gradient(f)))
        if group == "pv":
            v = mod("physics.vector")
            N = v.ReferenceFrame("N")
            x, y, z = N.varlist
            F = a * y * z * N.x + b * x * z * N.y + c * x * y * N.z
            f = a * x * y + b * y * z + c * x * x
            if op == "transform":
                B = N.orientnew("B", "Axis", (m.pi / 2, N.z))
                return m.Tuple(*(a * B.x + b * B.y + c * B.z).to_matrix(N))
            if op == "gradient":
                val = v.gradient(f, N)
            if op == "curl":
                val = v.curl(F, N)
            if op == "divergence":
                val = v.divergence(F, N)
            if op == "laplacian":
                val = v.divergence(v.gradient(f, N), N)
            if op == "potential":
                val = v.gradient(v.scalar_potential(v.gradient(f, N), N), N)
            if op == "conservative":
                return m.sympify(v.is_conservative(v.gradient(f, N)))
            if op == "divcurl":
                val = v.divergence(v.curl(F, N), N)
            if op == "curlgrad":
                val = v.curl(v.gradient(f, N), N)
            sub = {x: 2, y: 3, z: 4}
            return (
                m.Tuple(*[w.subs(sub) for w in val.to_matrix(N)])
                if hasattr(val, "to_matrix")
                else m.sympify(val).subs(sub)
            )
        if group == "units":
            u = mod("physics.units")
            si = mod("physics.units.systems.si").SI
            if op == "cgs":
                system = mod("physics.units.systems.cgs").cgs_gauss
                base = u.gram * u.centimeter / u.second**2
                return m.cancel(
                    u.convert_to(
                        a * u.newton,
                        [u.gram, u.centimeter, u.second],
                        unit_system=system,
                    )
                    / base
                )
            if op == "kmh":
                return m.cancel(
                    u.convert_to(a * u.kilometer / u.hour, u.meter / u.second)
                    / (u.meter / u.second)
                )
            if op == "inch":
                return m.cancel(u.convert_to(a * u.inch, u.meter) / u.meter)
            if op == "newton":
                return m.cancel(
                    u.convert_to(a * u.newton, [u.kilogram, u.meter, u.second])
                    / (u.kilogram * u.meter / u.second**2)
                )
            if op == "light":
                return m.cancel(
                    u.convert_to(u.speed_of_light, u.meter / u.second)
                    / (u.meter / u.second)
                )
            if op == "planck":
                return m.cancel(
                    u.convert_to(u.planck, u.joule * u.second) / (u.joule * u.second)
                )
            if op == "prefix":
                return u.kilo.scale_factor * u.micro.scale_factor
            if op == "dimension":
                ds = si.get_dimension_system()
                x = si.get_quantity_dimension(u.joule)
                y = si.get_quantity_dimension(u.newton) * si.get_quantity_dimension(
                    u.meter
                )
                return m.sympify(ds.equivalent_dims(x, y))
            if op == "inconsistent":
                try:
                    si._collect_factor_and_dimension(u.meter + u.second)
                except ValueError:
                    return m.true
                return m.false
        if group == "beam":
            B = mod("physics.continuum_mechanics.beam").Beam
            beam = B(a, 1, 1)
            r, s = m.symbols("R S")
            beam.apply_load(r, 0, -1)
            beam.apply_load(s, a, -1)
            beam.apply_load(-b, c, -1)
            beam.solve_for_reaction_loads(r, s)
            if op == "reactions":
                return m.Tuple(beam.reaction_loads[r], beam.reaction_loads[s])
            x = beam.variable
            evaluate = beam.shear_force() if op == "shear" else beam.bending_moment()
            return m.Tuple(
                *(evaluate.subs(x, m.Rational(p, 2)) for p in (c, c + a, 2 * a + 2))
            )
        raise AssertionError(self.op)


GEO = [
    "hull",
    "area",
    "centroid",
    "moments",
    "concave",
    "concave_polygon",
    "line_cross",
    "segment_distance",
    "polygon_encloses",
    "circle_inside",
    "circle_intersection",
    "ellipse_inside",
    "ellipse_tangent",
    "plane_hit",
    "plane_distance",
    "plane_parallel",
    "line3d_distance",
    "plane_contains",
]
VECTOR = [
    "gradient",
    "divergence",
    "curl",
    "laplacian",
    "divcurl",
    "curlgrad",
    "transform",
]
PV = [*VECTOR, "potential", "conservative"]
UNITS = [
    "kmh",
    "inch",
    "newton",
    "cgs",
    "light",
    "planck",
    "prefix",
    "dimension",
    "inconsistent",
]
BEAM = ["reactions", "shear", "moment"]


def controls():
    yield Case("geo:concave", [1, 2, 3, 4])
    yield Case("geo:polygon_encloses", [4, 3, 4, 2])
    yield Case("geo:ellipse_inside", [3, 4, 3, 0])
    yield Case("beam:reactions", [6, 12, 2, 0])


def generate(seed, repeats):
    yield from controls()
    r = Random(seed)
    for _ in range(repeats):
        args = [r.randint(2, 7), r.randint(2, 8), r.randint(-2, 8), r.randint(-2, 8)]
        for group, ops in [("geo", GEO), ("pv", PV), ("units", UNITS)]:
            for op in ops:
                yield Case(group + ":" + op, args)
        for system in ("cartesian", "cylindrical", "spherical"):
            for op in VECTOR + (
                ["potential", "conservative"] if system == "cartesian" else []
            ):
                yield Case("vector:" + system + "_" + op, args)
        for op in BEAM:
            yield Case("beam:" + op, [args[0], args[1], r.randrange(1, args[0]), 0])
