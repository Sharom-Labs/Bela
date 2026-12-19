//! The parts of a `CoordSys3D` node: `CoordSys3D(Str(name),
//! transformation[, parent][, Tuple(names)])`, where the trailing `Tuple`
//! of six `Str`s (non-default names of the base vectors and scalars) is
//! not one of SymPy's arguments.

use super::is_coordsys;
use crate::expr::{Compound, Expr, Node};

/// The default names of the base scalars for a transformation.
pub fn default_variables(t: &Expr) -> [&'static str; 3] {
    match t.node() {
        Node::Str(s) if &**s == "spherical" => ["r", "theta", "phi"],
        Node::Str(s) if &**s == "cylindrical" => ["r", "theta", "z"],
        Node::Str(_) | Node::Compound(Compound::Tuple, _) => ["x", "y", "z"],
        _ => ["x1", "x2", "x3"],
    }
}

/// The default names of the base vectors.
pub const DEFAULT_VECTORS: [&str; 3] = ["i", "j", "k"];

/// The text of a `Str` node (empty for anything else).
pub fn str_of(e: &Expr) -> &str {
    match e.node() {
        Node::Str(s) => s,
        _ => "",
    }
}

/// The name of a system.
pub fn sys_name(sys: &Expr) -> &str {
    str_of(&sys.args()[0])
}

/// The transformation argument of a system.
pub fn sys_transformation(sys: &Expr) -> &Expr {
    &sys.args()[1]
}

/// The parent of a system, if it has one.
pub fn sys_parent(sys: &Expr) -> Option<&Expr> {
    sys.args().get(2).filter(|p| is_coordsys(p))
}

/// The names of the base vectors and of the base scalars.
pub fn sys_names(sys: &Expr) -> ([&str; 3], [&str; 3]) {
    match sys.args().last() {
        Some(t)
            if matches!(t.node(), Node::Compound(Compound::Tuple, _)) && sys.args().len() > 2 =>
        {
            let n = t.args();
            (
                [str_of(&n[0]), str_of(&n[1]), str_of(&n[2])],
                [str_of(&n[3]), str_of(&n[4]), str_of(&n[5])],
            )
        }
        _ => (DEFAULT_VECTORS, default_variables(sys_transformation(sys))),
    }
}

/// The arguments of a system as SymPy has them (without the names).
pub fn sys_sympy_args(sys: &Expr) -> &[Expr] {
    match sys_parent(sys) {
        Some(_) => &sys.args()[..3],
        None => &sys.args()[..2],
    }
}
