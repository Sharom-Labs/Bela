//! The interval evaluation of an implicit plot's expression (what the
//! source's interval-math lambdified function computes). The expression is
//! compiled once into a tree of interval operations; each cell of the
//! adaptive raster then only runs the arithmetic. Errors the source raises
//! while evaluating (unknown names, unconvertible constants) are kept in the
//! tree and raised at the same point of the evaluation.
use pyo3::basic::CompareOp;
use pyo3::exceptions::PyNameError;
use pyo3::prelude::*;
use pyo3::types::{PyFloat, PyTuple};

use super::base::{B, root};

#[derive(Clone, Copy)]
enum Fold {
    Add,
    Mul,
    And,
    Or,
    Xor,
}

enum Node<'py> {
    Var(usize),
    Const(B<'py>),
    Fold(Fold, Vec<Node<'py>>),
    /// `sqrt(b)`, `1/b`, `1/sqrt(b)`, `b**e`.
    Sqrt(Box<Node<'py>>),
    Recip(Box<Node<'py>>),
    RecipSqrt(Box<Node<'py>>),
    Pow(Box<Node<'py>>, Box<Node<'py>>),
    Rel(CompareOp, Box<Node<'py>>, Box<Node<'py>>),
    Not(Box<Node<'py>>),
    Call(B<'py>, Vec<Node<'py>>),
    Fail(PyErr),
}

/// The compiled expression with the `lib_interval` functions it calls.
pub(super) struct IntervalEval<'py> {
    py: Python<'py>,
    sqrt: B<'py>,
    invert: B<'py>,
    one: B<'py>,
    root: Node<'py>,
}

fn is(e: &B<'_>, class: &B<'_>) -> PyResult<bool> {
    e.is_instance(class)
}

struct Compiler<'py> {
    lib: Bound<'py, PyModule>,
    vars: [B<'py>; 2],
    classes: Vec<(&'static str, B<'py>)>,
}

impl<'py> Compiler<'py> {
    fn class(&self, name: &str) -> &B<'py> {
        &self
            .classes
            .iter()
            .find(|(n, _)| *n == name)
            .expect("class")
            .1
    }

    fn func(&self, name: &str) -> Result<B<'py>, PyErr> {
        let undefined = || PyNameError::new_err(format!("name '{name}' is not defined"));
        if name.contains("__") || name == "import_module" || name == "interval" {
            return Err(undefined());
        }
        self.lib.getattr(name).map_err(|_| undefined())
    }

    fn compile(&self, e: &B<'py>) -> PyResult<Node<'py>> {
        let py = e.py();
        for (i, v) in self.vars.iter().enumerate() {
            if e.eq(v)? {
                return Ok(Node::Var(i));
            }
        }
        let args: Vec<B<'py>> = e.getattr("args")?.try_iter()?.collect::<PyResult<_>>()?;
        let isa = |n: &str| is(e, self.class(n));
        if isa("Integer")? {
            return Ok(match py.import("builtins")?.getattr("int")?.call1((e,)) {
                Ok(v) => Node::Const(v),
                Err(err) => Node::Fail(err),
            });
        }
        if e.getattr("is_Number")?.is_truthy()? || isa("NumberSymbol")? {
            return Ok(match py.get_type::<PyFloat>().call1((e,)) {
                Ok(v) => Node::Const(v),
                Err(err) => Node::Fail(err),
            });
        }
        if isa("Symbol")? {
            return Ok(Node::Fail(PyNameError::new_err(format!(
                "name '{}' is not defined",
                e.str()?
            ))));
        }
        let all = |kind: Fold| -> PyResult<Node<'py>> {
            Ok(Node::Fold(
                kind,
                args.iter()
                    .map(|a| self.compile(a))
                    .collect::<PyResult<_>>()?,
            ))
        };
        let one = |i: usize| -> PyResult<Box<Node<'py>>> { Ok(Box::new(self.compile(&args[i])?)) };
        if isa("Add")? {
            return all(Fold::Add);
        }
        if isa("Mul")? {
            return all(Fold::Mul);
        }
        if isa("Pow")? {
            let x = &args[1];
            let half = root(py)?.getattr("Rational")?.call1((1, 2))?;
            if x.eq(&half)? {
                return Ok(Node::Sqrt(one(0)?));
            }
            if x.eq(-1)? {
                return Ok(Node::Recip(one(0)?));
            }
            if x.eq(half.neg()?)? {
                return Ok(Node::RecipSqrt(one(0)?));
            }
            return Ok(Node::Pow(one(0)?, one(1)?));
        }
        for (name, op) in [
            ("StrictLessThan", CompareOp::Lt),
            ("StrictGreaterThan", CompareOp::Gt),
            ("LessThan", CompareOp::Le),
            ("GreaterThan", CompareOp::Ge),
            ("Equality", CompareOp::Eq),
            ("Unequality", CompareOp::Ne),
        ] {
            if isa(name)? {
                return Ok(Node::Rel(op, one(0)?, one(1)?));
            }
        }
        // SymPy evaluates the printed `a & b`, `a | b`, `a ^ b` and `~a`.
        if isa("And")? {
            return all(Fold::And);
        }
        if isa("Or")? {
            return all(Fold::Or);
        }
        if isa("Xor")? {
            return all(Fold::Xor);
        }
        if isa("Not")? {
            return Ok(Node::Not(one(0)?));
        }
        let name = e
            .getattr("func")?
            .getattr("__name__")?
            .extract::<String>()?;
        match self.func(&name) {
            Ok(f) => Ok(Node::Call(
                f,
                args.iter()
                    .map(|a| self.compile(a))
                    .collect::<PyResult<_>>()?,
            )),
            Err(err) => Ok(Node::Fail(err)),
        }
    }
}

impl<'py> IntervalEval<'py> {
    /// Compile `expr` in the variables `vars`.
    pub(super) fn new(expr: &B<'py>, vars: [B<'py>; 2]) -> PyResult<Self> {
        let py = expr.py();
        let lib = py.import("sympy_bela.plotting.intervalmath.lib_interval")?;
        let r = root(py)?;
        let mut classes = Vec::new();
        for n in [
            "Integer",
            "NumberSymbol",
            "Symbol",
            "Add",
            "Mul",
            "Pow",
            "StrictLessThan",
            "StrictGreaterThan",
            "LessThan",
            "GreaterThan",
            "Equality",
            "Unequality",
            "And",
            "Or",
            "Xor",
            "Not",
        ] {
            classes.push((n, r.getattr(n)?));
        }
        let c = Compiler { lib, vars, classes };
        let root = c.compile(expr)?;
        Ok(Self {
            py,
            sqrt: c.lib.getattr("sqrt")?,
            invert: py.import("operator")?.getattr("invert")?,
            one: 1i64.into_pyobject(py)?.into_any(),
            root,
        })
    }

    /// The expression's value over the intervals `x` and `y`.
    pub(super) fn eval(&self, x: &B<'py>, y: &B<'py>) -> PyResult<B<'py>> {
        self.run(&self.root, [x, y])
    }

    fn run(&self, n: &Node<'py>, vals: [&B<'py>; 2]) -> PyResult<B<'py>> {
        Ok(match n {
            Node::Var(i) => vals[*i].clone(),
            Node::Const(c) => c.clone(),
            Node::Fold(kind, items) => {
                let mut acc = self.run(&items[0], vals)?;
                for a in &items[1..] {
                    let b = self.run(a, vals)?;
                    acc = match kind {
                        Fold::Add => acc.add(b)?,
                        Fold::Mul => acc.mul(b)?,
                        Fold::And => acc.bitand(b)?,
                        Fold::Or => acc.bitor(b)?,
                        Fold::Xor => acc.bitxor(b)?,
                    };
                }
                acc
            }
            Node::Sqrt(b) => self.sqrt.call1((self.run(b, vals)?,))?,
            Node::Recip(b) => self.one.div(self.run(b, vals)?)?,
            Node::RecipSqrt(b) => self.one.div(self.sqrt.call1((self.run(b, vals)?,))?)?,
            Node::Pow(b, e) => self.run(b, vals)?.pow(self.run(e, vals)?, self.py.None())?,
            Node::Rel(op, a, b) => self.run(a, vals)?.rich_compare(self.run(b, vals)?, *op)?,
            Node::Not(a) => self.invert.call1((self.run(a, vals)?,))?,
            Node::Call(f, args) => {
                let v = args
                    .iter()
                    .map(|a| self.run(a, vals))
                    .collect::<PyResult<Vec<_>>>()?;
                f.call1(PyTuple::new(self.py, v)?)?
            }
            Node::Fail(e) => return Err(e.clone_ref(self.py)),
        })
    }
}
