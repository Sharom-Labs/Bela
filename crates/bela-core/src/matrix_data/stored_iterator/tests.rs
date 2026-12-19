use super::*;
use crate::{Context, matrix_data::MatrixStorage};
#[test]
fn views_detach_on_domain_conversion_and_close_after_errors() {
    let c = Context::new();
    let mut m = MatrixStorage::new(Matrix::new(1, 2, vec![c.one(), c.int(2)]), true);
    let mut view = m.iterator();
    m.set(0, 0, c.int(9));
    m.set(0, 1, c.div_(&c.one(), &c.int(2)));
    assert_eq!(view.next_item().unwrap().unwrap().1, c.int(9));
    assert_eq!(view.next_item().unwrap().unwrap().1, c.int(2));
    assert!(view.next_item().unwrap().is_none());
    assert!(view.source.is_none());
    let mut view = m.iterator();
    view.next_item().unwrap();
    m.set(0, 1, c.zero());
    assert!(
        matches!(view.next_item(),Err(Error::Runtime(ref s)) if s == "dictionary changed size during iteration")
    );
    assert!(view.next_item().unwrap().is_none());
    assert!(view.source.is_none());
}
#[test]
fn dictionary_compaction_and_key_churn_are_cursor_observable() {
    let mut d = Ordered::new();
    for i in 0..5 {
        d.insert(i, i);
    }
    let mut cursor = Cursor::new(&d);
    assert_eq!(cursor.next(&d).unwrap(), Some((0, 0)));
    d.remove(0);
    d.insert(5, 5);
    assert_eq!(cursor.next(&d).unwrap(), Some((2, 2)));
    let mut d = Ordered::new();
    d.insert(0, 0);
    d.insert(1, 1);
    let mut cursor = Cursor::new(&d);
    cursor.next(&d).unwrap();
    d.remove(0);
    d.insert(0, 7);
    assert_eq!(cursor.next(&d).unwrap(), Some((1, 1)));
    assert!(
        matches!(cursor.next(&d),Err(Error::Runtime(ref s)) if s == "dictionary keys changed during iteration")
    );
}
