//! `sympy.core.kind`: the mathematical kind of an expression, as the
//! `kind` properties of SymPy's classes compute it (`NumberKind`,
//! `BooleanKind`, `UndefinedKind`, `MatrixKind(NumberKind)` for
//! matrices, `TupleKind(*kinds)` for tuples and `SetKind(element_kind)`
//! for sets).

use crate::expr::{Compound, Expr, Func, Node};

/// SymPy's kinds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Kind {
    Undefined,
    Number,
    Boolean,
    /// `MatrixKind(NumberKind)`.
    Matrix,
    /// `TupleKind(*element_kinds)` (`sympy.core.containers`).
    Tuple(Vec<Kind>),
    /// `SetKind(element_kind)` (`sympy.sets.sets`); `SetKind()`, the kind
    /// of the empty set, has no element kind.
    Set(Option<Box<Kind>>),
    /// `KetKind`, `BraKind` and `OperatorKind` of `sympy.physics.quantum`.
    Ket,
    Bra,
    Operator,
}

impl Kind {
    /// `SetKind(element_kind)`.
    pub fn set_of(element: Kind) -> Kind {
        Kind::Set(Some(Box::new(element)))
    }

    /// `kind.element_kind` of a `SetKind` (`None` for `SetKind()`); a
    /// kind that isn't a `SetKind` has no element kind either.
    pub fn element_kind(&self) -> Option<&Kind> {
        match self {
            Kind::Set(Some(k)) => Some(k),
            _ => None,
        }
    }
}

/// `e.kind`.
pub fn kind(e: &Expr) -> Kind {
    if e.args().is_empty() {
        return kind_of(e);
    }
    crate::recursion::light_or(|| Kind::Undefined, || kind_of(e))
}

fn kind_of(e: &Expr) -> Kind {
    if let Some(kind) = crate::ext::operations::of(e).and_then(|family| family.kind(e)) {
        return kind;
    }
    match e.node() {
        Node::Number(_) => Kind::Number,
        Node::Special(s) if s.is_boolean() => Kind::Boolean,
        Node::Special(_) => Kind::Number,
        // A commutative symbol is a number.
        Node::Symbol(_) => {
            if crate::assume::ask(e, crate::assume::Fact::Commutative) == Some(true) {
                Kind::Number
            } else {
                Kind::Undefined
            }
        }
        // Addition is a group operation: the terms share a kind.
        Node::Add(a) => {
            let k = kind(&a[0]);
            if a[1..].iter().all(|x| kind(x) == k) {
                k
            } else {
                Kind::Undefined
            }
        }
        // `Mul._kind_dispatcher`: numbers make a number; numbers and
        // matrices (of numbers) a matrix (`num_mat_mul`, `mat_mat_mul`);
        // anything else is undefined.
        // The dispatcher is commutative: it reduces the *set* of kinds,
        // so a product of operators is an operator.
        Node::Mul(a) => {
            let mut kinds: Vec<Kind> = vec![];
            for x in a.iter() {
                let k = kind(x);
                if !kinds.contains(&k) {
                    kinds.push(k);
                }
            }
            if let [one] = &kinds[..] {
                return one.clone();
            }
            let mut k = Kind::Number;
            for x in kinds {
                k = match (k, x) {
                    (Kind::Number, Kind::Number) => Kind::Number,
                    // `sympy.physics.quantum.kind`'s registrations.
                    (Kind::Number, q @ (Kind::Ket | Kind::Bra | Kind::Operator))
                    | (q @ (Kind::Ket | Kind::Bra | Kind::Operator), Kind::Number) => q,
                    (Kind::Number | Kind::Matrix, Kind::Number | Kind::Matrix) => Kind::Matrix,
                    _ => return Kind::Undefined,
                };
            }
            k
        }
        Node::Pow([b, x]) => {
            if kind(x) == Kind::Number {
                kind(b)
            } else {
                Kind::Undefined
            }
        }
        Node::Func(Func::Exp, a) => kind(&a[0]),
        // `Dagger.kind` is its argument's kind (a remaining `adjoint` is of
        // a noncommutative symbol or function: undefined either way).
        Node::Func(Func::Adjoint, a) => kind(&a[0]),
        Node::Compound(Compound::Tuple, a) => Kind::Tuple(a.iter().map(kind).collect()),
        // `Set.kind` of an extension class that is a set (`GeometrySet`);
        // the others (a Point or a Plane) have none, below.
        Node::Compound(Compound::Ext(h), _) if h.has(crate::ext::flags::SET) => {
            Kind::set_of(Kind::Undefined)
        }
        Node::Compound(k, a) if k.is_set() => set_kind(*k, a),
        Node::Func(..) | Node::Apply(..) | Node::Str(_) => Kind::Undefined,
        Node::Compound(Compound::Derivative | Compound::Sum | Compound::Product, a) => kind(&a[0]),
        Node::Compound(k, _) if k.is_boolean() => Kind::Boolean,
        Node::Compound(..) => Kind::Undefined,
        Node::Opaque(..) if crate::matrix_node::is_matrix(e) => Kind::Matrix,
        Node::Opaque(c, _) if c.has(crate::opaque::hooks::BOOLEAN) => Kind::Boolean,
        Node::Opaque(c, _) if c.def().set_kind() == Some(Compound::Set) => {
            Kind::set_of(Kind::Undefined)
        }
        Node::Opaque(c, _) if let Some(k) = c.ext().and_then(|x| x.kind(e)) => k,
        Node::Opaque(..) => Kind::Undefined,
    }
}

/// `Set.kind` (each class's `_kind`).
fn set_kind(k: Compound, a: &[Expr]) -> Kind {
    use Compound as K;
    let is = |e: &Expr, c: Compound| matches!(e.node(), Node::Compound(h, _) if *h == c);
    // The kinds of `args` if they all agree, else `differ`.
    let common = |args: Vec<&Expr>, empty: Kind, differ: Kind| {
        let mut kinds = args.into_iter().map(kind);
        let Some(first) = kinds.next() else {
            return empty;
        };
        if kinds.all(|k| k == first) {
            first
        } else {
            differ
        }
    };
    match k {
        K::EmptySet => Kind::Set(None),
        K::MatrixSet => Kind::set_of(Kind::Matrix),
        K::Reals | K::Naturals | K::Naturals0 | K::Integers | K::Rationals => {
            Kind::set_of(Kind::Number)
        }
        K::Interval | K::Range => Kind::set_of(Kind::Number),
        K::FiniteSet => {
            if a.is_empty() {
                return Kind::Set(None);
            }
            let first = kind(&a[0]);
            if a[1..].iter().all(|x| kind(x) == first) {
                Kind::set_of(first)
            } else {
                Kind::set_of(Kind::Undefined)
            }
        }
        K::Union => common(
            a.iter().filter(|x| !is(x, K::EmptySet)).collect(),
            Kind::Set(None),
            Kind::set_of(Kind::Undefined),
        ),
        K::Intersection => common(
            a.iter().filter(|x| !is(x, K::UniversalSet)).collect(),
            Kind::set_of(Kind::Undefined),
            Kind::Set(None),
        ),
        K::DisjointUnion => common(
            a.iter().collect(),
            Kind::Set(None),
            Kind::set_of(Kind::Undefined),
        ),
        K::Complement => kind(&a[0]),
        K::ProductSet => Kind::set_of(Kind::Tuple(
            a.iter()
                .map(|s| match kind(s) {
                    Kind::Set(Some(e)) => *e,
                    _ => Kind::Undefined,
                })
                .collect(),
        )),
        K::ConditionSet | K::PowerSet => Kind::set_of(kind(&a[0])),
        K::ImageSet => Kind::set_of(match a[0].node() {
            Node::Compound(K::Lambda, l) => kind(&l[1]),
            _ => Kind::Undefined,
        }),
        // `ComplexRegion._kind` is the kind of its sets (SymPy's
        // `S.Complexes` has no arguments, and raises).
        K::CartesianComplexRegion | K::PolarComplexRegion => {
            a.first().map_or(Kind::Undefined, kind)
        }
        _ => Kind::set_of(Kind::Undefined),
    }
}
