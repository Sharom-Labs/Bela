use super::*;
#[derive(Clone, Debug, PartialEq)]
enum Node {
    Int(i64),
    List(Vec<Node>),
}
use Node::{Int, List};
struct Host;
fn number(n: &Node) -> Result<i64, &'static str> {
    if let Int(n) = n {
        Ok(*n)
    } else {
        Err("not a number")
    }
}
impl RevertHost for Host {
    type Scalar = Node;
    type Error = &'static str;
    fn zero(&self) -> Node {
        Int(0)
    }
    fn one(&self) -> Node {
        Int(1)
    }
    fn two(&self) -> Node {
        Int(2)
    }
    fn integer_one(&self) -> Node {
        Int(1)
    }
    fn truth(&self, a: &Node) -> Result<bool, Self::Error> {
        Ok(match a {
            Int(n) => *n != 0,
            List(v) => !v.is_empty(),
        })
    }
    fn equal(&self, a: &Node, b: &Node) -> Result<bool, Self::Error> {
        Ok(a == b)
    }
    fn neg(&self, a: &Node) -> Result<Node, Self::Error> {
        Ok(Int(-number(a)?))
    }
    fn add(&self, a: &Node, b: &Node) -> Result<Node, Self::Error> {
        match (a, b) {
            (List(a), List(b)) => Ok(List(a.iter().chain(b).cloned().collect())),
            _ => Ok(Int(number(a)? + number(b)?)),
        }
    }
    fn sub(&self, a: &Node, b: &Node) -> Result<Node, Self::Error> {
        Ok(Int(number(a)? - number(b)?))
    }
    fn mul(&self, a: &Node, b: &Node) -> Result<Node, Self::Error> {
        Ok(Int(number(a)? * number(b)?))
    }
    fn div(&self, _: &Node, _: &Node) -> Result<Node, Self::Error> {
        Err("unused division")
    }
    fn floor_div(&self, _: &Node, _: &Node) -> Result<Node, Self::Error> {
        Err("unused division")
    }
    fn remainder(&self, _: &Node, _: &Node) -> Result<Node, Self::Error> {
        Err("unused remainder")
    }
    fn square(&self, a: &Node) -> Result<Node, Self::Error> {
        Ok(Int(number(a)?.pow(2)))
    }
}
impl ComposeHost for Host {
    fn length(&self, v: &Node) -> Result<usize, Self::Error> {
        match v {
            List(v) => Ok(v.len()),
            _ => Err("scalar has no len"),
        }
    }
    fn item(&self, v: &Node, i: usize) -> Result<Node, Self::Error> {
        match v {
            List(v) => v.get(i).cloned().ok_or("index"),
            _ => Err("scalar index"),
        }
    }
    fn trailing(&self, v: &Node) -> Result<Node, Self::Error> {
        match v {
            List(v) => v.last().cloned().ok_or("index"),
            _ => Err("scalar index"),
        }
    }
    fn slice(&self, v: &Node, start: usize, stop: Option<usize>) -> Result<Node, Self::Error> {
        let List(v) = v else {
            return Err("scalar slice");
        };
        Ok(List(
            v[start.min(v.len())..stop.unwrap_or(v.len()).min(v.len())].to_vec(),
        ))
    }
    fn items(&self, v: &Node) -> Result<Vec<Node>, Self::Error> {
        match v {
            List(v) => Ok(v.clone()),
            _ => Err("scalar iterator"),
        }
    }
    fn list(&self, v: Vec<Node>) -> Node {
        List(v)
    }
    fn convert(&self, v: &Node) -> Result<Node, Self::Error> {
        Ok(Int(number(v)?))
    }
    fn canonical(&self, _: &Node, _: usize) -> Option<Dmp> {
        None
    }
    fn publish(&self, _: Dmp) -> Node {
        panic!("no canonical projection")
    }
    fn domain(&self) -> &Dom {
        &Dom::ZZ
    }
    fn inplace(&self, _: &str, _: &Node, _: &Node) -> Result<Option<Node>, Self::Error> {
        Ok(None)
    }
    fn type_error_message<'a>(&self, _: &'a Self::Error) -> Option<&'a str> {
        None
    }
    fn type_error(&self, _: String) -> Self::Error {
        "operator type error"
    }
}
#[test]
fn augmented_operator_messages_preserve_source_spelling() {
    assert_eq!(
        augmented_message("unsupported operand type(s) for +: 'int' and 'list'", "+").unwrap(),
        "unsupported operand type(s) for +=: 'int' and 'list'"
    );
    assert_eq!(augmented_message("custom failure", "+"), None);
}
fn leaf(v: &[i64]) -> Node {
    List(v.iter().copied().map(Int).collect())
}
#[test]
fn rank_errors_are_lazy_and_unused_arguments_are_not_read() {
    assert_eq!(compose(&Host, &Int(1), &leaf(&[]), 0), Err("scalar index"));
    assert_eq!(
        compose(&Host, &Int(0), &leaf(&[1, 2]), 0).unwrap(),
        leaf(&[])
    );
    let constant = List(vec![leaf(&[1])]);
    assert_eq!(
        compose(&Host, &constant, &Int(99), -2),
        Err("scalar has no len")
    );
    let shallow_zero = List(vec![leaf(&[])]);
    assert_eq!(
        compose(&Host, &shallow_zero, &Int(99), -2).unwrap(),
        shallow_zero
    );
    assert_eq!(compose(&Host, &constant, &Int(99), 1).unwrap(), constant);
    let malformed = List(vec![leaf(&[1]), leaf(&[1])]);
    assert_eq!(
        compose(&Host, &malformed, &constant, 3),
        Err("scalar has no len")
    );
    assert_eq!(
        compose(&Host, &List(vec![]), &List(vec![]), 1),
        Err("index")
    );
    let zero = List(vec![List(vec![leaf(&[])])]);
    assert_eq!(compose(&Host, &zero, &Int(99), 2).unwrap(), zero);
}
#[test]
fn multivariate_horner_and_square_preserve_the_mathematical_result() {
    let f = List(vec![leaf(&[1, 0]), leaf(&[2, 3])]);
    let g = List(vec![leaf(&[1]), leaf(&[1, 0])]);
    assert_eq!(
        compose(&Host, &f, &g, 1).unwrap(),
        List(vec![leaf(&[1, 0]), leaf(&[1, 2, 3])])
    );
    assert_eq!(
        compose(&Host, &leaf(&[1, 0, 0]), &leaf(&[1, 1]), 0).unwrap(),
        leaf(&[1, 2, 1])
    );
    let f = List(vec![leaf(&[1]), leaf(&[]), leaf(&[])]);
    let g = List(vec![leaf(&[1]), leaf(&[1])]);
    assert_eq!(
        compose(&Host, &f, &g, 1).unwrap(),
        List(vec![leaf(&[1]), leaf(&[2]), leaf(&[1])])
    );
}
