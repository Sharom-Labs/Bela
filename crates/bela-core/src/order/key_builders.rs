use super::*;

pub(super) fn class_key(e: &Expr) -> Key {
    let k = |a: i64, b: i64, n: &str| Key::tuple(vec![Key::Int(a), Key::Int(b), Key::str(n)]);
    match e.node() {
        Node::Compound(crate::Compound::Ext(h), _)
            if crate::ext::family(h.family).class_key(*h).is_some() =>
        {
            let (a, b) = crate::ext::family(h.family).class_key(*h).unwrap();
            k(a, b, h.name())
        }
        Node::Compound(crate::Compound::Ext(h), _) if h.has(crate::ext::flags::ATOM) => {
            k(2, 0, class_name(e))
        }
        Node::Number(_) => k(1, 0, "Number"),
        Node::Special(s) if s.is_number_class() => k(1, 0, "Number"),
        // WildFunction is a Function: Function.class_key with its class's
        // nargs, any number (Naturals0).
        Node::Symbol(s) if s.is_wild_function() => k(4, 0, "WildFunction"),
        // BooleanTrue and BooleanFalse are Basics: `Basic.class_key`.
        Node::Special(s @ (Special::True | Special::False)) => k(5, 0, s.class_name()),
        Node::Special(_) | Node::Symbol(_) | Node::Str(_) => k(2, 0, class_name(e)),
        Node::Mul(_) => k(3, 0, "Mul"),
        Node::Add(_) => k(3, 1, "Add"),
        Node::Pow(_) => k(3, 2, "Pow"),
        // Min and Max are not Functions: `Basic.class_key`.
        Node::Func(f @ (Func::Min | Func::Max), _) => k(5, 0, f.name()),
        // nargs is any number (Naturals0).
        Node::Func(Func::Piecewise, _) => k(4, 0, "Piecewise"),
        Node::Func(f, _) => {
            let i = match f {
                Func::Exp => 10,
                Func::Log => 11,
                Func::Sin => 20,
                Func::Cos => 21,
                Func::Tan => 22,
                Func::Cot => 23,
                Func::Sinh => 30,
                Func::Cosh => 31,
                Func::Tanh => 32,
                Func::Coth => 33,
                Func::Conjugate => 40,
                Func::Re => 41,
                Func::Im => 42,
                Func::Arg => 43,
                // no `eval`: nargs is any number (Naturals0)
                Func::Eis
                | Func::Lerchphi
                | Func::Meijerg
                | Func::ExpPolar
                | Func::BesseliTractable
                | Func::BesselkTractable => 0,
                // the integral transforms (no `nargs`)
                _ if f.is_transform() => 0,
                _ => 10000,
            };
            k(4, i, f.name())
        }
        Node::Apply(h, _) => {
            // Function.class_key: the built-in table by name, else 0 for
            // any number of arguments (Naturals0) and 10000 otherwise.
            let i = match h.name() {
                "exp" => 10,
                "log" => 11,
                "sin" => 20,
                "cos" => 21,
                "tan" => 22,
                "cot" => 23,
                "sinh" => 30,
                "cosh" => 31,
                "tanh" => 32,
                "coth" => 33,
                "conjugate" => 40,
                "re" => 41,
                "im" => 42,
                "arg" => 43,
                _ if h.nargs().is_none() => 0,
                _ => 10000,
            };
            k(4, i, h.name())
        }
        Node::Compound(
            c @ (crate::Compound::BaseScalar
            | crate::Compound::BaseVector
            | crate::Compound::BaseDyadic),
            _,
        ) => k(2, 0, c.name()),
        Node::Compound(c @ (crate::Compound::VectorMul | crate::Compound::DyadicMul), _) => {
            k(3, 0, c.name())
        }
        Node::Compound(c @ (crate::Compound::VectorAdd | crate::Compound::DyadicAdd), _) => {
            k(3, 1, c.name())
        }
        // Basic.class_key
        Node::Compound(c, _) => k(5, 0, c.without_claim().name()),
        // `Number.class_key()` is `(1, 0, 'Number')` for its subclasses too.
        Node::Opaque(c, _) if c.is_number_class() && c.spec().class_key == (1, 0) => {
            k(1, 0, "Number")
        }
        Node::Opaque(c, _) => {
            let (a, b) = c.spec().class_key;
            k(a, b, c.name())
        }
    }
}

pub(super) fn number_key(n: Coeff) -> Key {
    let class = Key::tuple(vec![Key::Int(1), Key::Int(0), Key::str("Number")]);
    Key::tuple(vec![
        class,
        Key::tuple(vec![Key::Int(0), Key::tuple(vec![])]),
        Key::tuple(vec![]),
        Key::Num(n),
    ])
}

pub(super) fn one_key() -> Key {
    ONE_KEY.clone()
}

/// `default_sort_key` of a Python tuple or list (`class` is `"tuple"` or
/// `"list"`) whose items have the keys `items`.
pub fn iterable_key(class: &str, items: Vec<Key>) -> Key {
    Key::tuple(vec![
        Key::tuple(vec![Key::Int(10), Key::Int(0), Key::str(class)]),
        Key::tuple(vec![Key::Int(items.len() as i64), Key::tuple(items)]),
        one_key(),
        Key::Num(Coeff::Num(Number::one())),
    ])
}

/// `str(e)` for an atom, as SymPy prints it.
pub fn atom_str(e: &Expr) -> String {
    match e.node() {
        Node::Number(Number::Float(f)) => crate::display::sympy_float_str(f),
        Node::Number(n) => n.to_string(),
        Node::Symbol(s) if s.dummy_index().is_some() => format!("_{}", s.name()),
        Node::Symbol(s) if s.is_wild() || s.is_wild_function() => format!("{}_", s.name()),
        Node::Symbol(s) => s.name().to_string(),
        Node::Special(s) => s.name().to_string(),
        Node::Str(s) => s.to_string(),
        // A name slot holding an expression (`MatrixSymbol(x + y, 2, 2)`):
        // SymPy's `expr.name` raises; the error reaches the caller.
        _ => {
            crate::build::defer_error(crate::Error::Attribute(format!(
                "'{}' object has no attribute 'name'",
                class_name(e)
            )));
            String::new()
        }
    }
}
