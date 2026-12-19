import {load_bela} from "./load-bela.mjs";

self.addEventListener("message", async ({data: manifest}) => {
  try {
    const {py} = await load_bela(manifest.wheel, manifest.indexURL, manifest.extension);
    py.runPython(`
import ast
import json
import operator
from sympy_bela import sympy as s

x = s.Symbol("x")
constants = {"x": x, "pi": s.pi, "E": s.E}
functions = {name: getattr(s, name) for name in ("sin", "cos", "tan", "exp", "log", "sqrt")}
functions["abs"] = s.Abs
binary = {ast.Add: operator.add, ast.Sub: operator.sub, ast.Mult: operator.mul,
          ast.Div: operator.truediv, ast.Pow: operator.pow}
unary = {ast.UAdd: operator.pos, ast.USub: operator.neg}

def expression(node):
    # Construct maths expressions from a small grammar; never execute input as Python.
    match node:
        case ast.Constant(value=value) if type(value) is int:
            return s.Integer(value)
        case ast.Constant(value=value) if type(value) is float:
            return s.Float(value)
        case ast.Name(id=name) if name in constants:
            return constants[name]
        case ast.BinOp(left=left, op=op, right=right) if type(op) in binary:
            return binary[type(op)](expression(left), expression(right))
        case ast.UnaryOp(op=op, operand=operand) if type(op) in unary:
            return unary[type(op)](expression(operand))
        case ast.Call(func=ast.Name(id=name), args=[argument], keywords=[]) if name in functions:
            return functions[name](expression(argument))
        case _:
            raise ValueError("Use x, numbers, pi, E, arithmetic, and functions such as sin(x).")

def calculate(text, action):
    try:
        expr = expression(ast.parse(text.strip(), mode="eval").body)
        value = {"diff": s.diff, "integrate": s.integrate,
                 "simplify": lambda expr, _: s.simplify(expr), "solve": s.solve}[action](expr, x)
        return json.dumps([str(value), s.latex(value)])
    except Exception as error:
        return json.dumps([f"Could not calculate: {error}", ""])
`);
    self.addEventListener("message", ({data: {text, action}}) => {
      try {
        py.globals.set("input_text", text);
        py.globals.set("input_action", action);
        self.postMessage({value: JSON.parse(py.runPython("calculate(input_text, input_action)"))});
      } catch (error) {
        self.postMessage({error: error.message});
      }
    });
    self.postMessage({ready: true});
  } catch (error) {
    self.postMessage({error: error.message});
  }
}, {once: true});
