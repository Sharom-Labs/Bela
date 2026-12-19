"""Local tool bindings. Each exposes call(op, args) -> a JSON-compatible value."""

from importlib import import_module

import sympy

from .judge import SYMBOLS, parse

OPERATIONS = {
    "integrate": "expr, lower, upper (oriented definite integral in x)",
    "solve": "expr (zero residual in real x), optional lower, lower_closed, upper (open), exclude (list)",
    "simplify": "expr in x",
    "limit": "expr in x, point, direction (+ or -)",
    "series": "expr in x, point, order (number of Taylor coefficients)",
    "det": "matrix (row-major)",
    "inv": "matrix (row-major)",
    "eigenvals": "matrix (row-major), returns eigenvalues repeated by multiplicity",
    "ode": "a, b, y0 (solve y' + a*y = b, y(0)=y0)",
    "jacobian": "exprs, variables (ordered names); returns Python source",
    "convert": "value, source, target (exact conversion, supported unit pairs only)",
}


class Unsupported(ValueError):
    """Operation unavailable on this backend or on the requested fragment."""


def root_filter(roots, args):
    lo, hi, excluded = args.get("lower"), args.get("upper"), args.get("exclude", [])
    return [
        r
        for r in roots
        if r.is_real is True
        and r not in excluded
        and (lo is None or (r >= lo if args.get("lower_closed") else r > lo))
        and (hi is None or r < hi)
    ]


def code(rows, variables):
    return (
        f"def jacobian({', '.join(variables)}):\n    return ["
        + ", ".join("[" + ", ".join(map(str, row)) + "]" for row in rows)
        + "]\n"
    )


class PythonBackend:
    operations = tuple(OPERATIONS)

    def __init__(self, api):
        self.api = api
        self.name = api.__name__
        self.version = api.__version__
        self.symbols = {name: api.Symbol(name, real=True) for name in SYMBOLS}
        self.x = self.symbols["x"]

    def parse(self, text, variables=""):
        # The independent judge validates the bounded grammar before the
        # selected engine parses its symbolic form with the same assumptions.
        validated = parse(text, variables)
        return (
            validated
            if self.api is sympy
            else self.api.sympify(str(validated), locals=self.symbols)
        )

    def call(self, op, args):
        s, x = self.api, self.x
        a = args
        if op in {"det", "inv", "eigenvals"}:
            matrix = s.Matrix(a["matrix"])
            if op == "inv":
                return [[str(v) for v in row] for row in matrix.inv().tolist()]
            if op == "eigenvals":
                return [
                    str(v)
                    for v, count in matrix.eigenvals().items()
                    for _ in range(count)
                ]
            return str(matrix.det())
        if op == "ode":
            y = s.Function("y")(x)
            return str(
                s.dsolve(
                    y.diff(x) + self.parse(a["a"]) * y - self.parse(a["b"], "x"),
                    y,
                    ics={y.subs(x, 0): a["y0"]},
                ).rhs
            )
        if op == "jacobian":
            variables = a["variables"]
            matrix = s.Matrix([self.parse(f, variables) for f in a["exprs"]])
            return code(
                matrix.jacobian([self.symbols[v] for v in variables]).tolist(),
                variables,
            )
        if op == "convert":
            units_api = import_module(f"{self.name}.physics.units")
            centimeter, hour, kilometer, meter, second = (
                getattr(units_api, name)
                for name in ("centimeter", "hour", "kilometer", "meter", "second")
            )
            convert_to = import_module(f"{self.name}.physics.units.util").convert_to

            value = s.Integer(a["value"])
            pair = a["source"], a["target"]
            if pair == ("degF", "degC"):
                result = (value - 32) * s.Rational(5, 9)
            else:
                units = {
                    ("km/h", "m/s"): (kilometer / hour, meter / second),
                    ("cm**2", "m**2"): (centimeter**2, meter**2),
                }
                if pair not in units:
                    raise Unsupported("unit pair")
                src, dst = units[pair]
                result = convert_to(value * src, dst) / dst
            return {"value": str(result), "unit": pair[1]}
        if op not in {"integrate", "simplify", "solve", "limit", "series"}:
            raise Unsupported(op)
        expr = self.parse(a["expr"], "x")
        if op == "integrate":
            return str(s.integrate(expr, (x, a["lower"], a["upper"])))
        if op == "solve":
            return list(map(str, root_filter(s.solve(expr, x), a)))
        if op == "simplify":
            return str(s.simplify(expr))
        if op == "limit":
            return str(s.limit(expr, x, a["point"], dir=a["direction"]))
        h = s.Dummy("h")
        jet = s.series(expr, x, a["point"], a["order"]).removeO()
        shifted = s.Poly(jet.subs(x, h + a["point"]), h)
        return [str(shifted.nth(i)) for i in range(a["order"])]


class SymPy(PythonBackend):
    def __init__(self):
        super().__init__(sympy)


class bela(PythonBackend):
    def __init__(self):
        import sympy_bela.sympy as sympy_bela

        super().__init__(sympy_bela)
        self.requests = 0

    def call(self, op, args):
        self.requests += 1
        return super().call(op, args)


class WolframStub:
    name = "wolfram-stub"
    version = None
    operations = ()

    def call(self, op, args):
        raise Unsupported(
            "No Wolfram runtime is bundled or invoked; implement call(op, args) locally only under an applicable license."
        )
