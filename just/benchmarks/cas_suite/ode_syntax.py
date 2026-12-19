"""Closed AST construction of published ODE commands, never eval/exec imports."""

import ast
import operator

from .worker import CONSTANTS, FUNCTIONS

OPS = {
    ast.Add: operator.add,
    ast.Sub: operator.sub,
    ast.Mult: operator.mul,
    ast.Div: operator.truediv,
    ast.Pow: operator.pow,
}
RELATIONS = {ast.Lt: "Lt", ast.LtE: "Le", ast.Gt: "Gt", ast.GtE: "Ge"}
CALLS = FUNCTIONS | {
    "complex",
    "Equality",
    "Unequality",
    "StrictLessThan",
    "StrictGreaterThan",
    "LessThan",
    "GreaterThan",
    "ComplexRootOf",
    "RootSum",
    "ExprCondPair",
    "Dummy",
    "Lambda",
    "ImmutableDenseMatrix",
    "MutableDenseMatrix",
    "symbols",
    "Symbol",
    "Function",
    "Eq",
    "Derivative",
    "Subs",
    "Rational",
    "Integer",
    "Float",
    "Tuple",
    "Matrix",
    "S",
    "Add",
    "Mul",
    "Pow",
    "factorial2",
    "Piecewise",
    "And",
    "Or",
    "Not",
    "Ne",
    "Lt",
    "Le",
    "Gt",
    "Ge",
    "Heaviside",
    "DiracDelta",
    "KroneckerDelta",
    "Integral",
    "Order",
    "RootOf",
    "CRootOf",
    "Sum",
    "Product",
    "exp_polar",
    "polar_lift",
    "besselj",
    "bessely",
    "besseli",
    "besselk",
    "airyai",
    "airybi",
    "airyaiprime",
    "airybiprime",
    "hyper",
    "meijerg",
    "sqrt",
    "conjugate",
    "re",
    "im",
    "sign",
    "Abs",
    "atan2",
    "loggamma",
    "RisingFactorial",
    "FallingFactorial",
}


def contains_text(value):
    if isinstance(value, str):
        return True
    if isinstance(value, dict):
        return any(contains_text(v) for pair in value.items() for v in pair)
    if isinstance(value, (list, tuple)):
        return any(contains_text(v) for v in value)
    return False


class Constructor:
    def __init__(self, backend):
        self.s = backend
        self.names = {n: getattr(backend, n) for n in CONSTANTS}
        self.names.update(
            {
                "True": True,
                "False": False,
                "true": True,
                "false": False,
                "nan": backend.nan,
                "zoo": backend.zoo,
            }
        )
        self.reading_candidate = False
        self.relative_jet = False
        self.functions = set()
        self.assigned = set()

    def visit(self, node):
        if isinstance(node, ast.Constant):
            if type(node.value) in (str, bool) or node.value is None:
                return node.value
            if type(node.value) is int:
                return self.s.Integer(node.value)
            if type(node.value) is float:
                return self.s.Float(repr(node.value))
        if isinstance(node, ast.Name):
            if node.id in self.names:
                return self.names[node.id]
            if node.id in CALLS:
                return getattr(self.s, node.id)
            raise ValueError(f"undefined published name: {node.id}")
        if (
            isinstance(node, ast.Compare)
            and len(node.ops) == 1
            and (relation := RELATIONS.get(type(node.ops[0])))
        ):
            return getattr(self.s, relation)(
                self.visit(node.left), self.visit(node.comparators[0])
            )
        if isinstance(node, ast.BinOp) and isinstance(node.op, (ast.BitAnd, ast.BitOr)):
            left, right = self.visit(node.left), self.visit(node.right)
            if not all(
                value is self.s.true
                or value is self.s.false
                or getattr(value, "is_Relational", False)
                or isinstance(value, (self.s.And, self.s.Or))
                for value in (left, right)
            ):
                raise ValueError("only symbolic boolean operands are supported")
            return (self.s.And if isinstance(node.op, ast.BitAnd) else self.s.Or)(
                left, right
            )
        if isinstance(node, ast.BinOp) and type(node.op) in OPS:
            return OPS[type(node.op)](self.visit(node.left), self.visit(node.right))
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, (ast.UAdd, ast.USub)):
            value = self.visit(node.operand)
            return -value if isinstance(node.op, ast.USub) else value
        if isinstance(node, (ast.Tuple, ast.List, ast.Set)):
            items = [self.visit(n) for n in node.elts]
            return tuple(items) if isinstance(node, ast.Tuple) else items
        if isinstance(node, ast.Dict):
            return {
                self.visit(k): self.visit(v)
                for k, v in zip(node.keys, node.values, strict=True)
            }
        if isinstance(node, ast.Call):
            args = [self.visit(n) for n in node.args]
            if any(k.arg is None or k.arg.startswith("_") for k in node.keywords):
                raise ValueError("unsafe keyword")
            kwargs = {k.arg: self.visit(k.value) for k in node.keywords}
            factory = (
                isinstance(node.func, ast.Name)
                and node.func.id not in self.assigned
                and node.func.id
                in {
                    "symbols",
                    "Symbol",
                    "Function",
                    "Dummy",
                    "Integer",
                    "Rational",
                    "Float",
                    "S",
                }
            )
            if factory and any(
                contains_text(a) and not isinstance(a, str) for a in args
            ):
                raise ValueError("nested string constructor arguments are unsupported")
            if contains_text(args) and not factory:
                raise ValueError("string expressions require closed AST construction")
            if any(contains_text(value) for value in kwargs.values()):
                raise ValueError("string constructor keywords are unsupported")
            if isinstance(node.func, ast.Name) and node.func.id in self.assigned:
                if node.func.id not in self.functions:
                    raise ValueError("published name is not callable")
                return self.names[node.func.id](*args, **kwargs)
            if (
                self.reading_candidate
                and isinstance(node.func, ast.Name)
                and node.func.id == "TupleArg"
                and not kwargs
            ):
                return tuple(args)
            if isinstance(node.func, ast.Name) and node.func.id in CALLS:
                name = {"ln": "log", "abs": "Abs"}.get(node.func.id, node.func.id)
                if name == "complex":
                    # Published Python's builtin complex(), including its float
                    # conversion, not an invented undefined mathematical function.
                    return self.s.sympify(complex(*args, **kwargs))
                if name == "S" and len(args) == 1 and isinstance(args[0], str):
                    return self.expression(args[0])
                if name not in {
                    "symbols",
                    "Symbol",
                    "Function",
                    "Dummy",
                    "Integer",
                    "Rational",
                    "Float",
                } and any(isinstance(a, str) for a in args):
                    raise ValueError(
                        "string expressions require closed AST construction"
                    )
                if name == "Dummy" and "dummy_index" in kwargs:
                    # Dummy stores this metadata verbatim; a SymPy Integer here
                    # makes equality asymmetric against Python-int indices.
                    kwargs["dummy_index"] = int(kwargs["dummy_index"])
                if self.relative_jet and (
                    name == "Piecewise"
                    or (
                        name == "Add" and any(isinstance(a, self.s.Order) for a in args)
                    )
                ):
                    # An amplitude's order is relative to its indicial mode.
                    # Do not use SymPy's absolute-order simplification here.
                    kwargs["evaluate"] = False
                if name == "ExprCondPair":
                    return self.s.functions.elementary.piecewise.ExprCondPair(
                        *args, **kwargs
                    )
                if name == "ComplexRootOf":
                    return self.s.polys.rootoftools.ComplexRootOf(*args, **kwargs)
                return getattr(self.s, name)(*args, **kwargs)
            if isinstance(node.func, ast.Name) and node.func.id in self.functions:
                return self.names[node.func.id](*args, **kwargs)
            if (
                isinstance(node.func, ast.Call)
                and isinstance(node.func.func, ast.Name)
                and node.func.func.id == "Function"
            ):
                return self.visit(node.func)(*args, **kwargs)
            if isinstance(node.func, ast.Attribute) and node.func.attr in {
                "subs",
                "diff",
            }:
                if any(isinstance(a, str) for a in args):
                    raise ValueError("string method arguments are not expressions")
                return getattr(self.visit(node.func.value), node.func.attr)(
                    *args, **kwargs
                )
        raise ValueError(f"unsupported ODE syntax: {ast.dump(node)[:180]}")

    def expression(self, text):
        return self.visit(ast.parse(text, mode="eval").body)

    def candidate(self, text):
        # bela serializes hypergeometric parameter vectors as TupleArg.
        self.reading_candidate = True
        try:
            tree = ast.parse(text, mode="eval").body
            self.relative_jet = (
                isinstance(tree, ast.Call)
                and isinstance(tree.func, ast.Name)
                and tree.func.id in {"Eq", "Equality"}
                and len(tree.args) == 2
                and isinstance(rhs := tree.args[1], ast.Call)
                and isinstance(rhs.func, ast.Name)
                and rhs.func.id == "Piecewise"
                and any(
                    isinstance(v, ast.Name) and v.id == "Order" for v in ast.walk(rhs)
                )
            )
            return self.visit(tree)
        finally:
            self.reading_candidate = False
            self.relative_jet = False

    def assign(self, target, value):
        if isinstance(target, ast.Name) and not target.id.startswith("__"):
            self.names[target.id] = value
            self.assigned.add(target.id)
            if callable(value) and not isinstance(value, self.s.Basic):
                self.functions.add(target.id)
            return
        if isinstance(target, (ast.Tuple, ast.List)) and len(target.elts) == len(value):
            for t, v in zip(target.elts, value, strict=True):
                self.assign(t, v)
            return
        raise ValueError("unsupported ODE assignment")

    def program(self, text):
        for node in ast.parse(text).body:
            if (
                isinstance(node, ast.ImportFrom)
                and node.module == "sympy"
                and [n.name for n in node.names] == ["*"]
            ):
                continue
            if isinstance(node, ast.Assign):
                value = self.visit(node.value)
                for target in node.targets:
                    self.assign(target, value)
                continue
            if (
                isinstance(node, ast.Expr)
                and isinstance(node.value, ast.Call)
                and isinstance(node.value.func, ast.Name)
                and node.value.func.id == "dsolve"
            ):
                call = node.value
                args = [self.visit(n) for n in call.args]
                if any(k.arg is None for k in call.keywords):
                    raise ValueError("expanded dsolve keywords are unsupported")
                kwargs = {k.arg: self.visit(k.value) for k in call.keywords}
                if contains_text(args) or any(
                    contains_text(v) for k, v in kwargs.items() if k != "hint"
                ):
                    raise ValueError("string dsolve expressions are unsupported")
                if not args:
                    raise ValueError("dsolve missing ODE")
                return args, kwargs
            raise ValueError("unexpected published statement")
        raise ValueError("no dsolve command")
