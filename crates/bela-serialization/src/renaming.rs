//! Which `Subs` files can hold.
//!
//! The engine finds equal `Subs` by renaming their variables, which evaluates
//! everything that contains them. A held expression could start a
//! computation of any size that way: `((2 + x - x)**100000)**100000` in a
//! `Subs` is a number with 10^10 digits. So the size of what can come out is
//! estimated first, from above, without computing anything. The writer and
//! the reader ask the same question.
//!
//! What contains a variable is rebuilt. Undefined functions, derivatives,
//! and tuples don't look into their arguments then. Sums, products, powers,
//! and the engine's functions do: all that they can see is measured
//! ([`Size`]), whether it contains a variable or not. Differentiation makes
//! a `Subs` only around a derivative of a function of its variable, which
//! passes.
//!
//! The estimates are integers, so that every machine gives the same answer.

use std::collections::{HashMap, HashSet};

use bela_core::{Compound, Expr, Func, Node, Number, Special};

/// How many `Subs` may be inside each other, each with a variable of the
/// next one in its arguments. The cost can double with each.
const NESTED: u32 = 8;

/// The most variables of one `Subs`.
const VARIABLES: usize = 100;

/// The most that the parts which evaluate may measure together: bits of
/// numbers, and terms of sums written out.
const MEASURE: u64 = 1 << 16;

/// How much longer evaluating a node takes than looking at it.
const EVALUATION: u64 = 256;

/// The highest power that symbols may get when nested powers are multiplied:
/// many rules of the engine count up to an exponent.
const DEGREE: u64 = 1 << 12;

/// The highest precision of Floats that reach elementary functions.
const PRECISION: u64 = 4096;

/// What evaluating one of the functions costs which are neither elementary
/// nor harmless, and what may reach it. All values are from measuring each
/// function with integers, fractions, sums, and Floats of every size.
struct Work {
    /// The largest numbers, in bits. They can make far larger ones, or long
    /// sums, from them.
    argument: u64,
    /// The highest precision of Floats.
    precision: u64,
    cost: u64,
}

/// `None` if even small numbers can take very long.
fn work(f: Func) -> Option<Work> {
    use Func as F;
    let (argument, precision, cost) = match f {
        F::Jacobi => return None,
        // Their parameters are added up, and only Floats start a computation.
        F::Hyper => (1024, 64, 1 << 13),
        F::Meijerg => (1024, 0, 1 << 13),
        F::Gegenbauer | F::AssocLaguerre | F::Lerchphi | F::Appellf1 | F::Marcumq => {
            (3, 64, 1 << 17)
        }
        F::Zeta
        | F::DirichletEta
        | F::Polylog
        | F::Harmonic
        | F::Bernoulli
        | F::Euler
        | F::Genocchi
        | F::Andre
        | F::Legendre
        | F::Laguerre => (4, 64, 1 << 17),
        F::Binomial
        | F::RisingFactorial
        | F::FallingFactorial
        | F::Polygamma
        | F::Multigamma
        | F::AssocLegendre
        | F::Besselk
        | F::Expint
        | F::Betainc
        | F::BetaincRegularized
        | F::Lowergamma
        | F::Uppergamma => (7, 64, 1 << 17),
        _ => (7, 64, 1 << 13),
    };
    Some(Work {
        argument,
        precision,
        cost,
    })
}

/// The largest numbers, in bits, in constants that are not elementary.
const CONSTANT: u64 = 4;

/// The cost of one of these functions of symbols and 0, 1, or -1 alone.
const SYMBOLIC: u64 = 1 << 10;

/// How large a point may be, in nodes written out as a tree, that the engine
/// names by its text.
const TEXT_NODES: usize = 1000;

/// What making one `Subs` costs, counted in nodes looked at.
#[derive(Clone, Copy)]
pub(crate) struct Cost {
    pub nodes: u64,
    /// The same without making the `Subs` in its points again.
    renamed: u64,
    nested: u32,
}

/// The costs of the `Subs` of a file, by address. They are kept, so that no
/// address is used again.
#[derive(Default)]
pub(crate) struct Costs(HashMap<usize, (Cost, Expr)>);

impl Costs {
    pub fn insert(&mut self, e: Expr, cost: Cost) {
        self.0.insert(e.id(), (cost, e));
    }

    /// What a `Subs` with these arguments costs, or why files can't hold it.
    /// Those inside it must have been entered.
    pub fn of(&self, args: &[Expr]) -> Result<Cost, String> {
        let [body, variables, points] = args else {
            unreachable!("its shape was checked")
        };
        let variables = variables.args();
        if variables.len() > VARIABLES {
            return Err(format!("a Subs with more than {VARIABLES} variables"));
        }
        // The engine replaces what equals a variable.
        let variables: HashSet<&Expr> = variables.iter().collect();
        let nodes = post_order(body);
        // Each variable is compared with each.
        let walked = (variables.len() * variables.len()) as u64
            + nodes.iter().map(|e| 1 + e.args().len() as u64).sum::<u64>();
        let mut cost = Cost {
            nodes: walked,
            renamed: walked,
            nested: 1,
        };
        let mut renamed = HashSet::new();
        // What a sum, product, power, or function of a variable looks at.
        let mut seen = Seen::default();
        for e in &nodes {
            if variables.contains(*e) {
                renamed.insert(e.id());
                continue;
            }
            if !e.args().iter().any(|a| renamed.contains(&a.id())) {
                continue;
            }
            renamed.insert(e.id());
            match e.node() {
                Node::Apply(..) | Node::Compound(Compound::Tuple, _) => {}
                // The numbers of times are added up.
                Node::Compound(Compound::Derivative, args) => {
                    for count in &args[1..] {
                        seen.enter(&count.args()[1])?;
                    }
                }
                Node::Compound(Compound::Subs, _) => {
                    let (inner, _) = self.0.get(&e.id()).expect("a Subs that was read before");
                    cost.nodes = cost.nodes.saturating_add(inner.nodes);
                    cost.renamed = cost.renamed.saturating_add(inner.renamed);
                    cost.nested = cost.nested.max(inner.nested + 1);
                }
                Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(..) => seen.enter(e)?,
                _ => return Err(with(e)),
            }
        }
        if cost.nested > NESTED {
            return Err(format!("more than {NESTED} Subs inside each other"));
        }
        let mut printed = Printed::default();
        let mut inside = HashSet::new();
        let mut named = 0u64;
        for point in points.args() {
            named = named.saturating_add(text(point, &mut printed, &mut inside)?);
        }
        if seen.total.max(printed.products.total) > MEASURE {
            return Err(too_large());
        }
        for part in [seen, printed.products, printed.constants] {
            named = (named)
                .saturating_add(part.evaluated)
                .saturating_add(part.total);
        }
        cost.nodes = cost.nodes.saturating_add(named);
        cost.renamed = cost.renamed.saturating_add(named);
        // A name has the numbers of the dummies in it, for which the `Subs`
        // in a point are made again.
        for id in inside {
            let (inner, _) = self.0.get(&id).expect("a Subs that was read before");
            cost.nodes = cost.nodes.saturating_add(inner.renamed);
        }
        Ok(cost)
    }
}

fn with(e: &Expr) -> String {
    format!(
        "a Subs with this in its body, where it depends on the variable: {}",
        bela_core::order::class_name(e)
    )
}

fn too_large() -> String {
    "a Subs with a held expression or a power in it that could give a very large result".into()
}

/// The nodes that a function of the engine can look at in its arguments, or
/// `None` if they could evaluate to something large.
pub(crate) fn cost_of_arguments(e: &Expr) -> Option<u64> {
    let mut seen = Seen::default();
    e.args().iter().try_for_each(|a| seen.enter(a)).ok()?;
    Some(seen.sizes.len() as u64 + seen.total)
}

/// Everything below `root` and itself once, children first.
fn post_order(root: &Expr) -> Vec<&Expr> {
    let mut seen = HashSet::from([root.id()]);
    let mut order = Vec::new();
    let mut stack = vec![(root, 0)];
    while let Some((e, next)) = stack.last_mut() {
        match e.args().get(*next) {
            Some(child) => {
                *next += 1;
                if seen.insert(child.id()) {
                    stack.push((child, 0));
                }
            }
            None => {
                order.push(*e);
                stack.pop();
            }
        }
    }
    order
}

/// The work for the name of a point, which is its text if it is small.
/// The `Subs` in it are added to `inside`.
fn text(point: &Expr, printed: &mut Printed, inside: &mut HashSet<usize>) -> Result<u64, String> {
    // Parents before children.
    let mut nodes: Vec<(&Expr, usize)> = vec![(point, 0)];
    let mut work = 0u64;
    let mut next = 0;
    while let Some(&(e, _)) = nodes.get(next) {
        work += 1 + e.args().len() as u64;
        nodes.extend(e.args().iter().map(|a| (a, next)));
        if nodes.len() > TEXT_NODES {
            return Ok(work);
        }
        next += 1;
    }
    // What has a symbol below it, and what has a class that can bind one.
    let mut symbols = vec![false; nodes.len()];
    let mut binding = vec![false; nodes.len()];
    for (i, (e, parent)) in nodes.iter().enumerate().rev() {
        symbols[i] |= matches!(e.node(), Node::Symbol(_));
        binding[i] |= matches!(e.node(), Node::Compound(..));
        symbols[*parent] |= symbols[i];
        binding[*parent] |= binding[i];
    }
    let mut constant = vec![false; nodes.len()];
    for (i, (e, parent)) in nodes.iter().enumerate() {
        let letters = match e.node() {
            Node::Symbol(s) => s.name().len(),
            Node::Str(s) => s.len(),
            Node::Apply(head, _) => head.name().len(),
            _ => 0,
        };
        work += letters as u64;
        match e.node() {
            Node::Compound(Compound::Subs, _) => {
                inside.insert(e.id());
            }
            // Its cells are made as wide as the longest one, and a name in it
            // can become longer.
            _ if bela_core::matrix_node::is_explicit(e) => {
                let digits = printed.products.total / 512;
                work += nodes.len() as u64 * (16 + digits);
            }
            _ => {}
        }
        if matches!(
            e.node(),
            Node::Number(_) | Node::Add(_) | Node::Mul(_) | Node::Pow(_)
        ) {
            printed.products.enter(e)?;
        }
        let mut bound = || binding[i] && all_bound(e, &mut work);
        constant[i] = constant[*parent] || !symbols[i] || bound();
        if constant[i] {
            printed.constant(e)?;
        }
    }
    Ok(work)
}

/// Whether each symbol in `e` is a variable of something in it.
fn all_bound(e: &Expr, work: &mut u64) -> bool {
    let (mut bound, mut symbols) = (HashSet::new(), HashSet::new());
    let mut stack = vec![e];
    while let Some(e) = stack.pop() {
        *work += 1;
        match e.node() {
            Node::Symbol(_) => {
                symbols.insert(e.id());
            }
            // The variables are in tuples, or arguments themselves.
            Node::Compound(class, args) if *class != Compound::Derivative => {
                for a in args.iter().skip(1) {
                    let tuple = matches!(a.node(), Node::Compound(Compound::Tuple, _));
                    let variables = if tuple {
                        a.args()
                    } else {
                        std::slice::from_ref(a)
                    };
                    bound.extend(variables.iter().map(Expr::id));
                }
            }
            _ => {}
        }
        stack.extend(e.args());
    }
    symbols.is_subset(&bound)
}

fn large_number(e: &Expr) -> String {
    format!(
        "a Subs with a large or very precise number in {}",
        bela_core::order::class_name(e)
    )
}

/// A class in a point that could be a constant.
fn with_class(e: &Expr) -> String {
    let name = match e.node() {
        Node::Compound(Compound::ExprCondPair, _) => "Piecewise with a constant piece".into(),
        _ => bela_core::order::class_name(e).to_string(),
    };
    format!("a Subs at a point with this in it: {name}")
}

fn with_constant(e: &Expr) -> String {
    format!(
        "a Subs with this function of constants in it: {}",
        bela_core::order::class_name(e)
    )
}

/// The functions of several arguments that are quickly computed for small
/// constants. All those of one argument are.
fn is_quick_constant(f: Func) -> bool {
    use Func as F;
    matches!(
        f,
        F::Besselj
            | F::Bessely
            | F::Beta
            | F::Binomial
            | F::Expint
            | F::FallingFactorial
            | F::Harmonic
            | F::Heaviside
            | F::Hyper
            | F::KroneckerDelta
            | F::Lowergamma
            | F::Mod
            | F::OwensT
            | F::Polygamma
            | F::RisingFactorial
            | F::Uppergamma
    )
}

/// What printing a point evaluates: its products and powers, and the
/// constants in its sums, to put them in order.
struct Printed {
    products: Seen,
    constants: Seen,
}

impl Default for Printed {
    fn default() -> Self {
        Printed {
            products: Seen {
                text: true,
                ..Seen::default()
            },
            constants: Seen::default(),
        }
    }
}

impl Printed {
    fn constant(&mut self, e: &Expr) -> Result<(), String> {
        match e.node() {
            Node::Func(..) => self.constants.enter(e),
            Node::Compound(
                Compound::Tuple | Compound::TupleArg | Compound::Derivative | Compound::Subs,
                _,
            ) => Ok(()),
            Node::Compound(..) => Err(with_class(e)),
            _ => Ok(()),
        }
    }
}

/// How large the result of evaluating an expression can be, whatever its
/// symbols become the same as.
#[derive(Clone, Copy)]
struct Size {
    /// Every number in the result has its absolute value and that of its
    /// inverse below 2^bits. 0 if there is none but 0, 1, and -1.
    bits: u64,
    /// The terms if all products and powers of sums are written out.
    terms: u64,
    /// The same if every symbol is a sum of a real and an imaginary part.
    complex: u64,
    /// The highest power of anything, with nested powers multiplied.
    degree: u64,
    /// The precision of the Floats.
    precision: u64,
}

const LEAF: Size = Size {
    bits: 0,
    terms: 1,
    complex: 2,
    degree: 1,
    precision: 0,
};

/// The sizes of what evaluation can look at.
#[derive(Default)]
struct Seen {
    /// The nodes without symbols, but for numbers and named constants.
    constants: HashSet<usize>,
    /// Only what printing evaluates: functions stay as they are, and sums
    /// are not written out.
    text: bool,
    sizes: HashMap<usize, Size>,
    total: u64,
    /// What evaluating costs, in nodes looked at.
    evaluated: u64,
}

impl Seen {
    /// Measure `root` and what is below it.
    fn enter(&mut self, root: &Expr) -> Result<(), String> {
        let mut stack = vec![(root, false)];
        while let Some((e, finished)) = stack.pop() {
            if self.sizes.contains_key(&e.id()) {
                continue;
            }
            if !finished && !self.is_leaf(e)? {
                stack.push((e, true));
                stack.extend(e.args().iter().map(|a| (a, false)));
                continue;
            }
            let size = self.size(e)?;
            if finished {
                self.constant(e)?;
                self.evaluated = self.evaluated.saturating_add(self.cost(e));
            }
            self.sizes.insert(e.id(), size);
            let terms = if self.text { 0 } else { size.terms };
            let arguments = e.args().len() as u64;
            let parts = self.parts(e);
            self.total = [size.bits, terms, size.precision, arguments, parts]
                .into_iter()
                .fold(self.total, u64::saturating_add);
            if self.total > MEASURE || size.degree > DEGREE {
                return Err(too_large());
            }
        }
        Ok(())
    }

    /// The terms of real and imaginary parts that a power is split into, to
    /// find out about its branch: `(b**e)**f`, and `b**(1/log(b))`.
    fn parts(&self, e: &Expr) -> u64 {
        let Node::Pow([base, exponent]) = e.node() else {
            return 0;
        };
        let nested = matches!(
            base.node(),
            Node::Pow(_) | Node::Func(Func::Exp | Func::ExpPolar, _)
        );
        let plain = matches!(exponent.node(), Node::Number(_) | Node::Symbol(_));
        if !nested && plain {
            return 0;
        }
        (self.sizes[&base.id()].complex).saturating_add(self.sizes[&exponent.id()].complex)
    }

    /// What evaluating a node costs that has a size.
    fn cost(&self, e: &Expr) -> u64 {
        let sizes = || e.args().iter().map(|a| self.sizes[&a.id()]);
        // Floats of the usual precision cost nothing more.
        let precision = sizes().map(|a| a.precision).max().unwrap_or(0);
        let precise = if precision > 64 { 8 * precision } else { 0 };
        let work = match e.node() {
            // Each argument is compared with each.
            Node::Func(Func::Min | Func::Max, args) => {
                (1024 * args.len() as u64).saturating_mul(args.len() as u64)
            }
            Node::Func(f, _) if !is_elementary(*f) => match work(*f) {
                Some(work) if sizes().any(|a| a.bits > 0) => work.cost,
                _ => SYMBOLIC,
            },
            _ => EVALUATION,
        };
        work + precise
    }

    /// Constants are computed numerically, for their signs and their order.
    fn constant(&mut self, e: &Expr) -> Result<(), String> {
        let constant = |a: &Expr| {
            matches!(a.node(), Node::Number(_) | Node::Special(_))
                || self.constants.contains(&a.id())
        };
        if self.text || !e.args().iter().all(constant) {
            return Ok(());
        }
        if let Node::Func(f, args) = e.node()
            && !is_elementary(*f)
        {
            if !(args.len() == 1 || is_quick_constant(*f)) {
                return Err(with_constant(e));
            }
            let large = |a: &Expr| self.sizes[&a.id()].bits > CONSTANT;
            if *f != Func::Hyper && args.iter().any(large) {
                return Err(large_number(e));
            }
            self.evaluated += if args.len() == 1 { 1 << 14 } else { 1 << 16 };
        }
        self.constants.insert(e.id());
        Ok(())
    }

    fn is_leaf(&self, e: &Expr) -> Result<bool, String> {
        if self.text {
            return Ok(!matches!(
                e.node(),
                Node::Add(_) | Node::Mul(_) | Node::Pow(_)
            ));
        }
        is_leaf(e)
    }

    fn size(&self, e: &Expr) -> Result<Size, String> {
        if let Node::Number(n) = e.node() {
            return Ok(number(n));
        }
        if self.is_leaf(e)? {
            return Ok(LEAF);
        }
        let args: Vec<Size> = e.args().iter().map(|a| self.sizes[&a.id()]).collect();
        let sum = |of: fn(&Size) -> u64| args.iter().map(of).fold(0, u64::saturating_add);
        let product = |of: fn(&Size) -> u64| args.iter().map(of).fold(1, u64::saturating_mul);
        let precision = args.iter().map(|a| a.precision).max().unwrap_or(0);
        let bits = sum(|a| a.bits);
        let degree = args.iter().map(|a| a.degree).max().unwrap_or(1);
        Ok(match e.node() {
            Node::Add(_) => Size {
                bits: bits.saturating_add(width(args.len() as u64)),
                terms: sum(|a| a.terms),
                complex: sum(|a| a.complex),
                degree,
                precision,
            },
            Node::Mul(_) => Size {
                bits,
                terms: product(|a| a.terms),
                complex: product(|a| a.complex),
                degree: sum(|a| a.degree),
                precision,
            },
            Node::Pow([base, exponent]) => {
                let times = times(exponent, args[1].bits);
                let base_bits = match base.node() {
                    Node::Special(Special::E) => 2,
                    _ => args[0].bits,
                };
                Size {
                    bits: base_bits.saturating_mul(times),
                    terms: written_out(args[0].terms, times),
                    complex: written_out(args[0].complex, times),
                    degree: degree.saturating_mul(times.max(1)),
                    precision,
                }
            }
            Node::Func(f, _) => function(*f, e, &args, precision)?,
            _ => Size {
                bits,
                terms: sum(|a| a.terms),
                complex: sum(|a| a.complex),
                degree,
                precision,
            },
        })
    }
}

/// What nothing around it looks into.
fn is_leaf(e: &Expr) -> Result<bool, String> {
    match e.node() {
        Node::Number(_) | Node::Symbol(_) | Node::Special(_) | Node::Apply(..) => Ok(true),
        Node::Compound(Compound::Derivative | Compound::Subs, _) => Ok(true),
        Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(..) => Ok(false),
        // The parameters of hypergeometric functions.
        Node::Compound(Compound::Tuple | Compound::TupleArg, _) => Ok(false),
        _ => Err(with(e)),
    }
}

/// The bits of numbers up to `n`.
fn width(n: u64) -> u64 {
    u64::from(64 - n.saturating_sub(1).leading_zeros())
}

fn number(n: &Number) -> Size {
    let bits = |i: &bela_core::Integer| match i.to_i64() {
        Some(-1..=1) => 0,
        _ => i.bit_length(),
    };
    let (bits, precision) = match n {
        Number::Integer(i) => (bits(i), 0),
        Number::Rational(q) => (bits(q.numer()).max(bits(q.denom())), 0),
        Number::Float(x) => {
            let exponent: num_bigint::BigInt = x.mpf().exp.clone().into();
            let highest = exponent + x.mpf().man.bits();
            let bits = u64::try_from(highest.magnitude()).unwrap_or(u64::MAX);
            (bits.max(1), x.prec().unsigned_abs())
        }
    };
    Size {
        bits,
        terms: 1,
        complex: 1,
        degree: 1,
        precision,
    }
}

/// How often a power with this exponent can multiply its base by itself.
fn times(exponent: &Expr, bits: u64) -> u64 {
    let small = |i: &bela_core::Integer| i.to_i64().map_or(u64::MAX, i64::unsigned_abs);
    match exponent.node() {
        Node::Number(Number::Integer(i)) => small(i),
        Node::Number(Number::Rational(q)) => small(q.numer()),
        _ => 1u64.checked_shl(bits.min(64) as u32).unwrap_or(u64::MAX),
    }
}

/// The terms of the `n`-th power of a sum with `terms` terms.
fn written_out(terms: u64, n: u64) -> u64 {
    // The binomial coefficient of n + terms - 1 over the smaller one.
    let (small, large) = match terms.saturating_sub(1) {
        0 => return 1,
        k => (k.min(n), k.max(n)),
    };
    let mut result = 1u128;
    for i in 1..=small {
        result = result * (u128::from(large) + u128::from(i)) / u128::from(i);
        if result > u128::from(MEASURE) {
            return u64::MAX;
        }
    }
    result as u64
}

/// Whether evaluating the function is a matter of the size of its argument.
fn is_elementary(f: Func) -> bool {
    use Func as F;
    matches!(
        f,
        F::Exp
            | F::Log
            | F::Abs
            | F::Sign
            | F::Re
            | F::Im
            | F::Arg
            | F::Conjugate
            | F::Min
            | F::Max
            | F::Sin
            | F::Cos
            | F::Tan
            | F::Cot
            | F::Sec
            | F::Csc
            | F::Sinc
            | F::Asin
            | F::Acos
            | F::Atan
            | F::Atan2
            | F::Acot
            | F::Asec
            | F::Acsc
            | F::Sinh
            | F::Cosh
            | F::Tanh
            | F::Coth
            | F::Sech
            | F::Csch
            | F::Asinh
            | F::Acosh
            | F::Atanh
            | F::Acoth
            | F::Asech
            | F::Acsch
            | F::Erf
            | F::Erfc
            | F::Erfi
    )
}

/// The result of one of the engine's functions.
fn function(f: Func, e: &Expr, args: &[Size], precision: u64) -> Result<Size, String> {
    use Func as F;
    if is_elementary(f) && precision > PRECISION {
        return Err(too_large());
    }
    let sum = |of: fn(&Size) -> u64| args.iter().map(of).fold(0, u64::saturating_add);
    let bits = sum(|a| a.bits);
    let result = |bits: u64, terms: u64, complex: u64| Size {
        bits,
        terms,
        complex,
        degree: 1,
        precision,
    };
    Ok(match f {
        // A power of e; the logarithm of a number is the bits of the number.
        F::Exp => result(times(&e.args()[0], bits).saturating_mul(2), 1, 2),
        F::Log => result(width(bits.saturating_add(1)).saturating_add(1), 1, 2),
        // They split their argument into real and imaginary parts.
        F::Abs | F::Sign | F::Re | F::Im | F::Arg | F::Conjugate => {
            let complex = sum(|a| a.complex);
            result(bits, complex, complex)
        }
        // They compare each argument with each.
        F::Min | F::Max => {
            let pairs = (args.len() as u64).saturating_mul(args.len() as u64);
            result(bits, pairs, pairs.saturating_mul(2))
        }
        _ if is_elementary(f) => result(bits.saturating_add(4), 1, 2),
        _ => match work(f) {
            None => return Err(with(e)),
            Some(work)
                if precision > work.precision || args.iter().any(|a| a.bits > work.argument) =>
            {
                return Err(large_number(e));
            }
            _ if bits == 0 => result(8, 8, 16),
            _ => result(1024, 128, 256),
        },
    })
}
