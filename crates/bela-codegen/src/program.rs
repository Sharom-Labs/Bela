//! Shared-node CSE and lowering to a straight-line program.
//!
//! Every DAG node with more than one parent becomes a temporary. Everything
//! else is inlined into the single expression that uses it. Lowering also
//! turns SymPy-style forms into cheaper operations: `x + (-1)*y` becomes
//! `x - y`, `x * y**-1` becomes `x / y`, `x**2` becomes `x*x`, and
//! `x**(1/2)` becomes `sqrt(x)`.

use bela_core::hash::ExprMap;

use crate::graph::{Assoc, Graph, Id, Op};
use bela_core::{Error, Expr, Func, Integer, Node, Number, Result};

/// Integer powers up to this exponent are emitted as repeated multiplication.
const MAX_MUL_POWER: i64 = 4;

/// One expression in the lowered program.
#[derive(Clone, Debug, PartialEq)]
pub enum Code {
    /// The `i`-th program input.
    Input(usize),
    /// The `i`-th temporary.
    Temp(usize),
    Const(f64),
    /// `pos[0] + pos[1] + ... - neg[0] - neg[1] - ...`
    Sum {
        pos: Vec<Code>,
        neg: Vec<Code>,
    },
    /// `num[0] * num[1] * ... / (den[0] * den[1] * ...)`; an empty `num` is 1.
    Product {
        num: Vec<Code>,
        den: Vec<Code>,
    },
    Neg(Box<Code>),
    Sqrt(Box<Code>),
    /// General power `base ** exp`.
    Pow(Box<Code>, Box<Code>),
    Call(Func, Vec<Code>),
}

/// A straight-line program: temporaries assigned in order, then outputs.
#[derive(Clone, Debug)]
pub struct Program {
    /// Input symbols, in parameter order.
    pub inputs: Vec<Expr>,
    /// `temps[i]` is assigned to temporary `i`, and uses only earlier temporaries.
    pub temps: Vec<Code>,
    pub outputs: Vec<Code>,
}

/// Floating-point operation counts of a program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flops {
    pub add: u64,
    pub sub: u64,
    pub mul: u64,
    pub div: u64,
    pub neg: u64,
    pub sqrt: u64,
    pub pow: u64,
    /// Calls to other functions (sin, cos, exp, ...).
    pub call: u64,
}

impl Flops {
    pub fn total(&self) -> u64 {
        self.add + self.sub + self.mul + self.div + self.neg + self.sqrt + self.pow + self.call
    }

    fn count(&mut self, c: &Code) {
        match c {
            Code::Input(_) | Code::Temp(_) | Code::Const(_) => {}
            Code::Sum { pos, neg } => {
                let n = (pos.len() + neg.len()) as u64;
                if pos.is_empty() {
                    self.neg += 1;
                }
                self.add += (pos.len() as u64).saturating_sub(1);
                self.sub += neg.len() as u64 - u64::from(pos.is_empty());
                debug_assert!(n > 0);
                pos.iter().chain(neg).for_each(|x| self.count(x));
            }
            Code::Product { num, den } => {
                self.mul +=
                    (num.len() as u64).saturating_sub(1) + (den.len() as u64).saturating_sub(1);
                self.div += u64::from(!den.is_empty());
                num.iter().chain(den).for_each(|x| self.count(x));
            }
            Code::Neg(a) => {
                self.neg += 1;
                self.count(a);
            }
            Code::Sqrt(a) => {
                self.sqrt += 1;
                self.count(a);
            }
            Code::Pow(a, b) => {
                self.pow += 1;
                self.count(a);
                self.count(b);
            }
            Code::Call(_, args) => {
                self.call += 1;
                args.iter().for_each(|x| self.count(x));
            }
        }
    }
}

/// Optimization settings for [`Program::with_options`].
#[derive(Clone, Copy, Debug)]
pub struct ProgramOptions {
    /// Extract argument subsets shared by several sums or products (n-ary
    /// CSE). Without it, only whole shared subexpressions become temporaries.
    pub nary_cse: bool,
}

impl Default for ProgramOptions {
    fn default() -> Self {
        ProgramOptions { nary_cse: true }
    }
}

impl Program {
    /// Lower `outputs` into a program with parameters `inputs` (symbols),
    /// with default optimizations.
    pub fn new(inputs: &[Expr], outputs: &[Expr]) -> Result<Program> {
        Program::with_options(inputs, outputs, ProgramOptions::default())
    }

    pub fn with_options(
        inputs: &[Expr],
        outputs: &[Expr],
        opts: ProgramOptions,
    ) -> Result<Program> {
        let mut input_index: ExprMap<usize> = ExprMap::default();
        for (i, x) in inputs.iter().enumerate() {
            if !matches!(x.node(), Node::Symbol(_)) {
                return Err(Error::InvalidArgument(format!(
                    "program inputs must be symbols, not {x}"
                )));
            }
            if input_index.insert(x.clone(), i).is_some() {
                return Err(Error::InvalidArgument(format!("input {x} is listed twice")));
            }
        }
        if let Some(e) = bela_core::traverse::post_order(outputs)
            .into_iter()
            .find(|e| {
                matches!(
                    e.node(),
                    Node::Apply(..) | Node::Compound(..) | Node::Opaque(..)
                )
            })
        {
            return Err(Error::Unsupported(format!("code generation for {e}")));
        }
        let mut graph = Graph::from_exprs(outputs);
        if opts.nary_cse {
            graph.nary_cse();
        }
        let order = graph.topo_order();
        let shared = graph_temps(&graph, &order);
        let mut lw = Lowerer {
            g: &graph,
            inputs: input_index,
            temp_index: vec![None; graph.nodes.len()],
            temp_negated: vec![false; graph.nodes.len()],
            temps: Vec::new(),
        };
        for &n in &order {
            if shared[n] {
                // A product with a negative coefficient is stored as its
                // magnitude; users subtract it or flip their own sign.
                let code = match &graph.nodes[n].op {
                    Op::Assoc(Assoc::Mul) => {
                        let (negative, code) = lw.product(&graph.nodes[n].args)?;
                        lw.temp_negated[n] = negative;
                        code
                    }
                    _ => lw.inline(n)?,
                };
                lw.temp_index[n] = Some(lw.temps.len());
                lw.temps.push(code);
            }
        }
        let outputs = graph
            .roots
            .iter()
            .map(|&r| lw.operand(r))
            .collect::<Result<_>>()?;
        Ok(Program {
            inputs: inputs.to_vec(),
            temps: lw.temps,
            outputs,
        })
    }

    pub fn flops(&self) -> Flops {
        let mut f = Flops::default();
        self.temps
            .iter()
            .chain(&self.outputs)
            .for_each(|c| f.count(c));
        f
    }

    /// Run the program in `f64`, with the same operation order as emitted code.
    pub fn evaluate(&self, inputs: &[f64]) -> Vec<f64> {
        let mut temps = Vec::with_capacity(self.temps.len());
        for t in &self.temps {
            let v = eval_code(t, inputs, &temps);
            temps.push(v);
        }
        self.outputs
            .iter()
            .map(|o| eval_code(o, inputs, &temps))
            .collect()
    }
}

/// Non-leaf nodes that become temporaries: those with more than one
/// parent, plus bases of small integer powers (emitted as `b*b`, which
/// would otherwise duplicate `b`); aliases pass through.
fn graph_temps(g: &Graph, order: &[Id]) -> Vec<bool> {
    let mut parents = vec![0usize; g.nodes.len()];
    for &n in order {
        for &a in &g.nodes[n].args {
            parents[g.resolve(a)] += 1;
        }
    }
    for &r in &g.roots {
        parents[g.resolve(r)] += 1;
    }
    let mut temp = vec![false; g.nodes.len()];
    for &n in order {
        let node = &g.nodes[n];
        if matches!(node.op, Op::Leaf(_) | Op::Alias) {
            continue;
        }
        if parents[n] > 1 {
            temp[n] = true;
        }
        if let Op::Pow = node.op {
            let b = g.resolve(node.args[0]);
            let repeated = g
                .leaf(node.args[1])
                .and_then(Expr::as_number)
                .is_some_and(needs_repeated_base);
            if repeated && g.leaf(b).is_none() {
                temp[b] = true;
            }
        }
    }
    temp
}

/// Whether `b**x` is emitted with `b` appearing more than once.
fn needs_repeated_base(x: &Number) -> bool {
    match x {
        Number::Integer(Integer::Small(k)) => (2..=MAX_MUL_POWER).contains(&k.abs()),
        Number::Rational(r) => {
            // k + 1/2 with k >= 1, emitted as b**k * sqrt(b)
            r.denom() == &Integer::Small(2)
                && r.numer()
                    .to_i64()
                    .is_some_and(|n| n.abs() >= 3 && n.abs() <= 2 * MAX_MUL_POWER + 1)
        }
        _ => false,
    }
}

struct Lowerer<'g> {
    g: &'g Graph,
    inputs: ExprMap<usize>,
    temp_index: Vec<Option<usize>>,
    /// Whether a temporary holds the negation of its node's value.
    temp_negated: Vec<bool>,
    temps: Vec<Code>,
}

impl Lowerer<'_> {
    fn is_temp(&self, n: Id) -> bool {
        self.temp_index[self.g.resolve(n)].is_some()
    }

    fn number(&self, n: Id) -> Option<&Number> {
        self.g.leaf(n).and_then(Expr::as_number)
    }

    /// Code referring to node `n`: its temporary if it has one, else inlined.
    fn operand(&self, n: Id) -> Result<Code> {
        let n = self.g.resolve(n);
        match self.temp_index[n] {
            Some(i) if self.temp_negated[n] => Ok(Code::Neg(Box::new(Code::Temp(i)))),
            Some(i) => Ok(Code::Temp(i)),
            None => self.inline(n),
        }
    }

    fn inline(&self, n: Id) -> Result<Code> {
        let n = self.g.resolve(n);
        let node = &self.g.nodes[n];
        Ok(match &node.op {
            Op::Leaf(e) => match e.node() {
                Node::Symbol(_) => match self.inputs.get(e) {
                    Some(&i) => Code::Input(i),
                    None => {
                        return Err(Error::InvalidArgument(format!(
                            "symbol {e} is not a program input"
                        )));
                    }
                },
                Node::Number(v) => Code::Const(v.to_f64()),
                _ => Code::Const(f64::NAN),
            },
            Op::Assoc(Assoc::Add) => {
                let (mut pos, mut neg) = (Vec::new(), Vec::new());
                for &a in &node.args {
                    let (negative, code) = self.signed(a)?;
                    if negative {
                        neg.push(code)
                    } else {
                        push_term(&mut pos, &mut neg, code)
                    }
                }
                order_operands(&mut pos, true);
                order_operands(&mut neg, true);
                Code::Sum { pos, neg }
            }
            Op::Assoc(Assoc::Mul) => {
                let (negative, code) = self.product(&node.args)?;
                if negative {
                    Code::Neg(Box::new(code))
                } else {
                    code
                }
            }
            Op::Pow => self.power(node.args[0], node.args[1])?,
            Op::Func(f) => Code::Call(
                *f,
                node.args
                    .iter()
                    .map(|&a| self.operand(a))
                    .collect::<Result<_>>()?,
            ),
            Op::Alias => unreachable!("resolved above"),
        })
    }

    /// A sum term as `(is_negative, magnitude)`.
    fn signed(&self, n: Id) -> Result<(bool, Code)> {
        let r = self.g.resolve(n);
        if let Some(i) = self.temp_index[r] {
            return Ok((self.temp_negated[r], Code::Temp(i)));
        }
        if let Some(v) = self.number(r) {
            if v.is_negative() {
                return Ok((true, Code::Const(-v.to_f64())));
            }
        }
        match &self.g.nodes[r].op {
            Op::Assoc(Assoc::Mul) => self.product(&self.g.nodes[r].args),
            _ => Ok((false, self.inline(r)?)),
        }
    }

    /// A product as `(is_negative, magnitude)`.
    fn product(&self, args: &[Id]) -> Result<(bool, Code)> {
        let (mut num, mut den) = (Vec::new(), Vec::new());
        let mut negative = false;
        for &a in args {
            let r = self.g.resolve(a);
            if let Some(v) = self.number(r) {
                negative ^= v.is_negative();
                let m = v.to_f64().abs();
                if m != 1.0 {
                    num.push(Code::Const(m));
                }
                continue;
            }
            let node = &self.g.nodes[r];
            if matches!(node.op, Op::Pow)
                && !self.is_temp(r)
                && self.number(node.args[1]).is_some_and(Number::is_negative)
            {
                let pos = self.number(node.args[1]).unwrap().neg();
                push_factor(&mut den, self.power_number(node.args[0], &pos)?);
            } else if let Some(i) = self.temp_index[r] {
                negative ^= self.temp_negated[r];
                num.push(Code::Temp(i));
            } else {
                push_factor(&mut num, self.operand(r)?);
            }
        }
        order_operands(&mut num, false);
        order_operands(&mut den, false);
        Ok((
            negative,
            if num.len() == 1 && den.is_empty() {
                num.pop().unwrap()
            } else {
                Code::Product { num, den }
            },
        ))
    }

    fn power(&self, b: Id, x: Id) -> Result<Code> {
        match self.number(x) {
            Some(n) => self.power_number(b, n),
            None => Ok(Code::Pow(
                Box::new(self.operand(b)?),
                Box::new(self.operand(x)?),
            )),
        }
    }

    fn power_number(&self, b: Id, n: &Number) -> Result<Code> {
        let base = self.operand(b)?;
        if n.is_negative() {
            let pos = self.power_number(b, &n.neg())?;
            return Ok(Code::Product {
                num: vec![],
                den: vec![pos],
            });
        }
        match n {
            Number::Integer(Integer::Small(1)) => Ok(base),
            Number::Integer(Integer::Small(k)) if *k <= MAX_MUL_POWER => Ok(Code::Product {
                num: vec![base; *k as usize],
                den: vec![],
            }),
            Number::Rational(r) if r.denom() == &Integer::Small(2) => {
                let k = r.numer().to_i64().unwrap_or(i64::MAX) / 2; // floor for positive
                let sqrt = Code::Sqrt(Box::new(base.clone()));
                if k == 0 {
                    Ok(sqrt)
                } else if k <= MAX_MUL_POWER {
                    let mut num = vec![base; k as usize];
                    num.push(sqrt);
                    Ok(Code::Product { num, den: vec![] })
                } else {
                    Ok(Code::Pow(Box::new(base), Box::new(Code::Const(n.to_f64()))))
                }
            }
            _ => Ok(Code::Pow(Box::new(base), Box::new(Code::Const(n.to_f64())))),
        }
    }
}

/// Add a positive term to a sum, flattening a nested sum (which n-ary CSE
/// can leave inline when it has a single user).
fn push_term(pos: &mut Vec<Code>, neg: &mut Vec<Code>, c: Code) {
    match c {
        Code::Sum { pos: p, neg: n } => {
            pos.extend(p);
            neg.extend(n);
        }
        c => pos.push(c),
    }
}

/// Put operands in a readable order: inputs by index, then temporaries by
/// index, then other expressions; constants go first in products and last in
/// sums. Emitted code and [`Program::evaluate`] both follow this order.
fn order_operands(ops: &mut [Code], in_sum: bool) {
    ops.sort_by_key(|c| match c {
        Code::Const(_) if in_sum => (3, 0),
        Code::Const(_) => (0, 0),
        Code::Input(i) => (1, *i),
        Code::Temp(i) => (2, *i),
        _ => (2, usize::MAX),
    });
}

/// Add a factor to a product, flattening a nested division-free product.
fn push_factor(factors: &mut Vec<Code>, c: Code) {
    match c {
        Code::Product { num, den } if den.is_empty() => factors.extend(num),
        c => factors.push(c),
    }
}

fn eval_code(c: &Code, inputs: &[f64], temps: &[f64]) -> f64 {
    let ev = |x: &Code| eval_code(x, inputs, temps);
    match c {
        Code::Input(i) => inputs[*i],
        Code::Temp(i) => temps[*i],
        Code::Const(v) => *v,
        // Same operation order as the emitted code: left to right.
        Code::Sum { pos, neg } => {
            let mut terms = pos.iter().map(ev);
            let first = match terms.next() {
                Some(v) => v,
                None => -ev(&neg[0]),
            };
            let rest = if pos.is_empty() { &neg[1..] } else { &neg[..] };
            rest.iter()
                .fold(terms.fold(first, |a, b| a + b), |a, n| a - ev(n))
        }
        Code::Product { num, den } => {
            let n = num.iter().map(ev).reduce(|a, b| a * b).unwrap_or(1.0);
            match den.iter().map(ev).reduce(|a, b| a * b) {
                Some(d) => n / d,
                None => n,
            }
        }
        Code::Neg(a) => -ev(a),
        Code::Sqrt(a) => ev(a).sqrt(),
        Code::Pow(a, b) => ev(a).powf(ev(b)),
        Code::Call(f, args) => {
            bela_core::eval::apply(*f, &args.iter().map(ev).collect::<Vec<_>>())
        }
    }
}

#[cfg(test)]
#[path = "program/tests.rs"]
mod tests;
