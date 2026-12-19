use super::*;

#[test]
fn all_series_heads_keep_legacy_family_index_and_code() {
    for (i, &c) in SeriesClass::ALL.iter().enumerate() {
        let head = c.head();
        let Compound::Ext(h) = head else {
            panic!("not an Ext head")
        };
        assert_eq!(h.family, SERIES);
        assert_eq!(h.index, i as u16);
        assert_eq!(SeriesClass::of(head), Some(c));
        assert_eq!(
            head.code(),
            Compound::Ext(ExtHead::new(SERIES, i as u16, 0)).code()
        );
        assert_eq!(
            h.has(flags::SUBS),
            c.is_fourier() || (c.is_fps() && !c.is_finite_fps())
        );
        assert_eq!(h.has(flags::DERIVATIVE), c.is_fps());
    }
}
