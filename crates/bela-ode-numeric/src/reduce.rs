//! From symbolic equations in unknown functions of one variable to a
//! compiled first-order system `y' = f(t, y)`.
//!
//! Each unknown `f` of order `m` contributes the state `f, f', ...,
//! f^(m-1)`. The equations must be linear in the highest derivatives
//! `D` (an explicit system): `A(t, y) D + b(t, y) = 0`. When `A` is
//! diagonal, `D = -b / diag(A)` is compiled with its exact Jacobian;
//! otherwise `A` and `b` are compiled and `A D = -b` is solved at each
//! evaluation, with a finite-difference Jacobian.
use std::cell::RefCell;

use bela_core::diff::diff_many;
use bela_core::function::FunctionHead;
use bela_core::hash::{ExprMap, ExprSet};
use bela_core::subs::xreplace;
use bela_core::{Compound, Error, Expr, Node, Number, Result};
use bela_eval::{Instruction, Program, Scratch};

use crate::linalg;
use crate::system::Rhs;

fn invalid(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}

/// An initial condition's key: `f(c)` or `f^(order)(c)`.
#[derive(Clone, Debug)]
pub struct Condition {
    pub unknown: usize,
    pub order: usize,
    pub at: Expr,
}

fn unknown_of(e: &Expr, unknowns: &[FunctionHead]) -> Option<usize> {
    match e.node() {
        Node::Apply(h, _) => unknowns.iter().position(|u| u == h),
        _ => None,
    }
}

/// `Derivative(f(x), (x, n), ...)` as `(f's index, x, total order)`.
fn derivative_of(e: &Expr, unknowns: &[FunctionHead]) -> Result<Option<(usize, Expr, usize)>> {
    let Node::Compound(Compound::Derivative, args) = e.node() else {
        return Ok(None);
    };
    let Some(k) = unknown_of(&args[0], unknowns) else {
        return Ok(None);
    };
    let [x] = args[0].args() else {
        return Err(invalid(
            "numeric_solution needs unknown functions of one variable",
        ));
    };
    let mut order = 0usize;
    let one = e.context().one();
    for pair in &args[1..] {
        let (v, n) = match pair.node() {
            Node::Compound(Compound::Tuple, vn) if vn.len() == 2 => (&vn[0], &vn[1]),
            _ => (pair, &one),
        };
        let count = match n.node() {
            Node::Number(Number::Integer(i)) => i.to_i64().and_then(|i| usize::try_from(i).ok()),
            _ => None,
        };
        match count {
            Some(c) if v == x => order += c,
            _ => {
                return Err(invalid(format!(
                    "numeric_solution needs derivatives in the function's own variable: {e}"
                )));
            }
        }
    }
    Ok(Some((k, x.clone(), order)))
}

impl Condition {
    /// Read `f(c)` or `Subs(Derivative(f(x), x, n), x, c)`.
    pub fn parse(key: &Expr, unknowns: &[FunctionHead]) -> Result<Self> {
        let not_condition = || {
            invalid(format!(
                "given= keys must be an unknown or one of its derivatives at a point, such as f(0); got {key}"
            ))
        };
        if let Some(unknown) = unknown_of(key, unknowns) {
            let [at] = key.args() else {
                return Err(not_condition());
            };
            return Ok(Self {
                unknown,
                order: 0,
                at: at.clone(),
            });
        }
        let Node::Compound(Compound::Subs, args) = key.node() else {
            return Err(not_condition());
        };
        let (Some(variables), Some(points)) = (args.get(1), args.get(2)) else {
            return Err(not_condition());
        };
        let (Some((unknown, x, order)), [v], [at]) = (
            derivative_of(&args[0], unknowns)?,
            variables.args(),
            points.args(),
        ) else {
            return Err(not_condition());
        };
        if *v != x {
            return Err(not_condition());
        }
        Ok(Self {
            unknown,
            order,
            at: at.clone(),
        })
    }
}

enum Form {
    /// `rhs` gives `D`; `jacobian` gives, per unknown, `∂D_k/∂y` then `∂D_k/∂t`.
    Explicit { rhs: Program, jacobian: Program },
    /// Outputs `b` then `A` (row-major).
    Linear { program: Program },
}

/// A compiled explicit first-order system.
pub struct Reduced {
    /// The independent variable.
    pub variable: Expr,
    /// The order of each unknown.
    pub orders: Vec<usize>,
    offsets: Vec<usize>,
    n: usize,
    form: Form,
    /// See [`Rhs::degree`].
    degree: Option<u32>,
    peaks: Vec<(f64, f64)>,
}

struct Walk<'a> {
    unknowns: &'a [FunctionHead],
    variable: Option<Expr>,
    orders: Vec<usize>,
    seen: ExprSet,
    nodes: Vec<(Expr, usize, usize)>,
}

impl Walk<'_> {
    fn variable(&mut self, x: &Expr) -> Result<()> {
        if !matches!(x.node(), Node::Symbol(_)) {
            return Err(invalid(format!(
                "numeric_solution needs the unknowns applied to one variable, not to {x} (delay or functional equations are not supported)"
            )));
        }
        match &self.variable {
            Some(v) if v != x => Err(invalid(format!(
                "the unknowns are applied to different variables ({v} and {x})"
            ))),
            _ => {
                self.variable = Some(x.clone());
                Ok(())
            }
        }
    }

    fn visit(&mut self, e: &Expr) -> Result<()> {
        if !self.seen.insert(e.clone()) {
            return Ok(());
        }
        if let Some((k, x, order)) = derivative_of(e, self.unknowns)? {
            self.variable(&x)?;
            self.orders[k] = self.orders[k].max(order);
            self.nodes.push((e.clone(), k, order));
            return Ok(());
        }
        if let Some(k) = unknown_of(e, self.unknowns) {
            let [x] = e.args() else {
                return Err(invalid(
                    "numeric_solution needs unknown functions of one variable",
                ));
            };
            self.variable(x)?;
            self.nodes.push((e.clone(), k, 0));
            return Ok(());
        }
        if let Node::Compound(Compound::Derivative | Compound::Subs, _) = e.node() {
            return Err(invalid(format!(
                "numeric_solution cannot read the unevaluated derivative {e}; expand it first"
            )));
        }
        for a in e.args() {
            self.visit(a)?;
        }
        Ok(())
    }
}

fn compile(inputs: &[Expr], outputs: &[Expr]) -> Result<Program> {
    let program = Program::compile(inputs, outputs).map_err(|e| {
        invalid(format!(
            "the compiled evaluator cannot evaluate this right-hand side: {e} (unknown parameters must be given values)"
        ))
    })?;
    if program.requires_complex() {
        return Err(invalid("numeric_solution needs a real right-hand side"));
    }
    Ok(program)
}

/// Per output: a bound on its total degree in the inputs when the program
/// computes it as a polynomial.
fn degrees(program: &Program) -> Vec<Option<u32>> {
    let mut degree = vec![Some(1u32); program.input_count()];
    for op in program.instructions() {
        let of = |r: u32| degree[r as usize];
        let constant = |r: u32| of(r).filter(|&d| d == 0);
        let next = match *op {
            Instruction::Load(_) => Some(0),
            Instruction::Add(a, b) => of(a).zip(of(b)).map(|(a, b)| a.max(b)),
            Instruction::Mul(a, b) => of(a).zip(of(b)).and_then(|(a, b)| a.checked_add(b)),
            Instruction::PowI(a, e) => match u32::try_from(e) {
                Ok(e) => of(a).and_then(|a| a.checked_mul(e)),
                Err(_) => constant(a),
            },
            Instruction::Pow(a, b) => constant(a).and(constant(b)),
            Instruction::Unary(_, a) | Instruction::Elementary(_, a) => constant(a),
            Instruction::Binary(_, a, b) => constant(a).and(constant(b)),
            Instruction::Select(..) | Instruction::Numeric(_) => None,
        };
        degree.push(next);
    }
    let outputs = program.output_registers().iter();
    outputs.map(|&r| degree[r as usize]).collect()
}

/// The total degree of the whole right-hand side of a system of `m`
/// equations: the highest derivatives, and lower ones, which are components
/// of the state.
fn system_degree(form: &Form, m: usize) -> Option<u32> {
    let mut highest = match form {
        Form::Explicit { rhs, .. } => degrees(rhs),
        Form::Linear { program } => degrees(program),
    };
    // `A D = -b` gives polynomials `D` when `A` is constant.
    if highest.split_off(m).iter().any(|d| *d != Some(0)) {
        return None;
    }
    highest
        .into_iter()
        .try_fold(1, |max, d| d.map(|d| max.max(d)))
}

/// Reduce `equations` (each an expression equal to zero) in `unknowns`.
pub fn reduce(equations: &[Expr], unknowns: &[FunctionHead]) -> Result<Reduced> {
    let Some(first) = equations.first() else {
        return Err(invalid("numeric_solution needs at least one equation"));
    };
    if equations.len() != unknowns.len() {
        return Err(invalid(format!(
            "numeric_solution needs as many equations as unknowns ({} equations, {} unknowns)",
            equations.len(),
            unknowns.len()
        )));
    }
    let c = first.context();
    let mut walk = Walk {
        unknowns,
        variable: None,
        orders: vec![0; unknowns.len()],
        seen: ExprSet::default(),
        nodes: Vec::new(),
    };
    for e in equations {
        walk.visit(e)?;
    }
    let Some(variable) = walk.variable.clone() else {
        return Err(invalid(
            "the equations do not contain the unknown functions",
        ));
    };
    if let Some(k) = walk.orders.iter().position(|&m| m == 0) {
        return Err(invalid(format!(
            "{} is not differentiated in the equations (an algebraic unknown is not supported)",
            unknowns[k].name()
        )));
    }
    let mut offsets = Vec::with_capacity(unknowns.len());
    let mut n = 0;
    for &m in &walk.orders {
        offsets.push(n);
        n += m;
    }
    let state: Vec<Expr> = (0..n)
        .map(|_| c.dummy(Some("y"), &[], None))
        .collect::<Result<_>>()?;
    let highest: Vec<Expr> = (0..unknowns.len())
        .map(|_| c.dummy(Some("D"), &[], None))
        .collect::<Result<_>>()?;
    let mut map = ExprMap::default();
    for (node, k, order) in &walk.nodes {
        let value = if *order == walk.orders[*k] {
            highest[*k].clone()
        } else {
            state[offsets[*k] + order].clone()
        };
        map.insert(node.clone(), value);
    }
    let g = xreplace(equations, &map)?;
    let mut allowed: ExprSet = state.iter().chain(&highest).cloned().collect();
    allowed.insert(variable.clone());
    for e in &g {
        if let Some(extra) = c.free_symbols(e).into_iter().find(|s| !allowed.contains(s)) {
            return Err(invalid(format!(
                "the equations contain the symbol {extra} without a value; substitute numbers for parameters first"
            )));
        }
    }
    let m = unknowns.len();
    let mut a = vec![Vec::with_capacity(m); m];
    for d in &highest {
        for (i, column) in diff_many(&g, d)?.into_iter().enumerate() {
            a[i].push(column);
        }
    }
    let not_explicit = || {
        invalid(
            "numeric_solution needs equations linear in the highest derivatives (an explicit system)",
        )
    };
    for entry in a.iter().flatten() {
        let symbols = c.free_symbols(entry);
        if highest.iter().any(|d| symbols.contains(d)) {
            return Err(not_explicit());
        }
    }
    let zeros: ExprMap<Expr> = highest.iter().map(|d| (d.clone(), c.zero())).collect();
    let b = xreplace(&g, &zeros)?;
    let mut inputs = vec![variable.clone()];
    inputs.extend(state.iter().cloned());
    let diagonal = (0..m).all(|i| (0..m).all(|j| i == j || a[i][j].is_zero()));
    let (form, peaks) = if diagonal {
        let mut rhs = Vec::with_capacity(m);
        for (k, bk) in b.iter().enumerate() {
            if a[k][k].is_zero() {
                return Err(not_explicit());
            }
            rhs.push(c.div(&c.neg(bk)?, &a[k][k])?);
        }
        let mut partials = Vec::with_capacity(inputs.len());
        for v in &inputs {
            partials.push(diff_many(&rhs, v)?);
        }
        // Per unknown: ∂/∂y_0..y_{n-1}, then ∂/∂t.
        let mut jacobian = Vec::with_capacity(m * (n + 1));
        for k in 0..m {
            jacobian.extend((1..=n).map(|i| partials[i][k].clone()));
            jacobian.push(partials[0][k].clone());
        }
        (
            Form::Explicit {
                rhs: compile(&inputs, &rhs)?,
                jacobian: compile(&inputs, &jacobian)?,
            },
            crate::peaks::visible(&rhs, &variable)?,
        )
    } else {
        let mut outputs = b;
        outputs.extend(a.into_iter().flatten());
        (
            Form::Linear {
                program: compile(&inputs, &outputs)?,
            },
            crate::peaks::visible(&outputs, &variable)?,
        )
    };
    Ok(Reduced {
        variable,
        orders: walk.orders,
        offsets,
        n,
        degree: system_degree(&form, m),
        form,
        peaks,
    })
}

impl Reduced {
    pub fn dim(&self) -> usize {
        self.n
    }

    /// The state index of `unknown`'s derivative of the given order.
    pub fn index(&self, unknown: usize, order: usize) -> Option<usize> {
        (order < self.orders[unknown]).then(|| self.offsets[unknown] + order)
    }

    /// The right-hand side, with its own evaluation storage.
    pub fn rhs(&self) -> impl Rhs + '_ {
        Bound {
            system: self,
            work: RefCell::new(Work::default()),
        }
    }

    /// The highest derivative of each unknown at `(t, y)`.
    pub fn highest(&self, t: f64, y: &[f64]) -> Result<Vec<f64>> {
        let mut dy = vec![0.0; self.n];
        self.rhs().eval(t, y, &mut dy)?;
        Ok(self
            .orders
            .iter()
            .zip(&self.offsets)
            .map(|(m, o)| dy[o + m - 1])
            .collect())
    }
}

#[derive(Default)]
struct Work {
    scratch: Scratch<f64>,
    inputs: Vec<f64>,
    outputs: Vec<f64>,
    matrix: Vec<f64>,
    pivots: Vec<usize>,
}

struct Bound<'a> {
    system: &'a Reduced,
    work: RefCell<Work>,
}

impl Bound<'_> {
    fn run(&self, program: &Program, t: f64, y: &[f64], work: &mut Work) -> Result<()> {
        work.inputs.clear();
        work.inputs.push(t);
        work.inputs.extend_from_slice(y);
        work.outputs.resize(program.output_registers().len(), 0.0);
        program.evaluate_into(&work.inputs, &mut work.outputs, &mut work.scratch)
    }

    fn shift(&self, y: &[f64], dy: &mut [f64]) {
        let s = self.system;
        for (m, o) in s.orders.iter().zip(&s.offsets) {
            for j in 0..m - 1 {
                dy[o + j] = y[o + j + 1];
            }
        }
    }
}

/// Solve `A D = -b` for the highest derivatives `D`, in place of `b`.
fn solve_highest(matrix: &mut [f64], pivots: &mut Vec<usize>, b: &mut [f64]) {
    let m = b.len();
    pivots.resize(m, 0);
    b.iter_mut().for_each(|v| *v = -*v);
    if linalg::factor(matrix, m, pivots).is_none() {
        // A singular A: report a non-finite value so the integrator shrinks
        // the step or stops with a reason.
        b.iter_mut().for_each(|v| *v = f64::NAN);
    } else {
        linalg::solve(matrix, m, pivots, b);
    }
}

impl Rhs for Bound<'_> {
    fn dim(&self) -> usize {
        self.system.n
    }

    fn eval(&self, t: f64, y: &[f64], dy: &mut [f64]) -> Result<()> {
        let s = self.system;
        let work = &mut *self.work.borrow_mut();
        self.shift(y, dy);
        let m = s.orders.len();
        match &s.form {
            Form::Explicit { rhs, .. } => {
                self.run(rhs, t, y, work)?;
            }
            Form::Linear { program } => {
                self.run(program, t, y, work)?;
                let Work {
                    outputs,
                    matrix,
                    pivots,
                    ..
                } = work;
                matrix.clear();
                matrix.extend_from_slice(&outputs[m..]);
                outputs.truncate(m);
                solve_highest(matrix, pivots, outputs);
            }
        }
        for (k, (order, o)) in s.orders.iter().zip(&s.offsets).enumerate() {
            dy[o + order - 1] = work.outputs[k];
        }
        Ok(())
    }

    fn degree(&self) -> Option<u32> {
        self.system.degree
    }

    fn quadratic_peaks(&self) -> &[(f64, f64)] {
        &self.system.peaks
    }

    fn eval_many(&self, t: &[f64], y: &[f64], dy: &mut [f64]) -> Result<()> {
        let s = self.system;
        let work = &mut *self.work.borrow_mut();
        let points = t.len();
        let mut inputs = vec![t];
        inputs.extend(y.chunks_exact(points));
        // The component each output of the right-hand side belongs to.
        let highest = |k: usize| s.offsets[k] + s.orders[k] - 1;
        let mut columns = Vec::with_capacity(s.orders.len());
        for (i, column) in dy.chunks_exact_mut(points).enumerate() {
            if highest(columns.len()) == i {
                columns.push(column);
            } else {
                column.copy_from_slice(inputs[i + 2]);
            }
        }
        match &s.form {
            Form::Explicit { rhs, .. } => {
                rhs.evaluate_batch_into(points, &inputs, &mut columns, &mut work.scratch)
            }
            Form::Linear { program } => {
                let Work {
                    scratch,
                    outputs,
                    matrix,
                    pivots,
                    ..
                } = work;
                let m = columns.len();
                let mut coefficients = vec![0.0; m * m * points];
                let mut all: Vec<&mut [f64]> = columns.iter_mut().map(|c| &mut **c).collect();
                all.extend(coefficients.chunks_exact_mut(points));
                program.evaluate_batch_into(points, &inputs, &mut all, scratch)?;
                for p in 0..points {
                    outputs.clear();
                    outputs.extend(columns.iter().map(|c| c[p]));
                    matrix.clear();
                    matrix.extend(coefficients.iter().skip(p).step_by(points));
                    solve_highest(matrix, pivots, outputs);
                    for (column, v) in columns.iter_mut().zip(&*outputs) {
                        column[p] = *v;
                    }
                }
                Ok(())
            }
        }
    }

    fn jacobian(
        &self,
        t: f64,
        y: &[f64],
        f0: &[f64],
        jac: &mut [f64],
        ft: &mut [f64],
    ) -> Result<()> {
        let s = self.system;
        let Form::Explicit { jacobian, .. } = &s.form else {
            return finite_difference(self, t, y, f0, jac, ft);
        };
        let n = s.n;
        let work = &mut *self.work.borrow_mut();
        self.run(jacobian, t, y, work)?;
        jac.fill(0.0);
        ft.fill(0.0);
        for (k, (m, o)) in s.orders.iter().zip(&s.offsets).enumerate() {
            for j in 0..m - 1 {
                jac[(o + j) * n + o + j + 1] = 1.0;
            }
            let row = o + m - 1;
            let block = &work.outputs[k * (n + 1)..(k + 1) * (n + 1)];
            jac[row * n..(row + 1) * n].copy_from_slice(&block[..n]);
            ft[row] = block[n];
        }
        Ok(())
    }
}

/// The trait's default forward differences, callable from an override.
fn finite_difference(
    f: &dyn Rhs,
    t: f64,
    y: &[f64],
    f0: &[f64],
    jac: &mut [f64],
    ft: &mut [f64],
) -> Result<()> {
    struct Plain<'a>(&'a dyn Rhs);
    impl Rhs for Plain<'_> {
        fn dim(&self) -> usize {
            self.0.dim()
        }
        fn eval(&self, t: f64, y: &[f64], dy: &mut [f64]) -> Result<()> {
            self.0.eval(t, y, dy)
        }
    }
    Plain(f).jacobian(t, y, f0, jac, ft)
}
