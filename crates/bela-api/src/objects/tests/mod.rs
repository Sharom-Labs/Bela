//! Object-protocol tests organized by value family.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::objects::*;

fn point(c: &Context, x: i64, y: i64) -> Value {
    call(c, "Point2D", &[Value::Int(x), Value::Int(y)], &[]).unwrap()
}

mod containers;
mod geometry;
mod logic;
mod matrix_methods;
use matrix_methods as matrices;
mod ntheory;
mod numbers;
mod protocols;
mod solvers;
mod strings;
