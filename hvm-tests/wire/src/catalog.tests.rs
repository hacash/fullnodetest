#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: u8, name: &'static str) -> HostRowDesc {
        HostRowDesc {
            id,
            name,
            family: 0,
            params: &[],
            ret: ValueTy::U64,
        }
    }

    /// Distinct ids and names register and seal normally; `find` resolves
    /// the name uniquely.
    #[test]
    fn distinct_rows_seal_and_find() {
        let mut b = HostCatalogBuilder::new();
        b.add(row(1, "demo.one")).unwrap();
        b.add(row(2, "demo.two")).unwrap();
        let cat = b.seal_kinds(&[1, 2]).unwrap();
        assert_eq!(cat.len(), 2);
        assert_eq!(cat.find_kind("demo.one"), Some(1));
        assert_eq!(cat.find_kind("demo.two"), Some(2));
        assert!(cat.find_kind("demo.missing").is_none());
    }

    /// Duplicate row ids fail without overwriting the first row.
    #[test]
    fn duplicate_id_rejected() {
        let mut b = HostCatalogBuilder::new();
        b.add(row(1, "demo.one")).unwrap();
        let e = b.add(row(1, "demo.other")).unwrap_err();
        assert!(e.is(codes::ALREADY_REGISTERED), "got {e:?}");
        let cat = b.seal_kinds(&[1]).unwrap();
        assert_eq!(cat.len(), 1);
        assert_eq!(cat.get_kind(1).unwrap().name, "demo.one");
    }

    /// Duplicate row names are rejected even under a different id: `find`
    /// can never silently resolve to one of two rows.
    #[test]
    fn duplicate_name_rejected() {
        let mut b = HostCatalogBuilder::new();
        b.add(row(1, "demo.dup")).unwrap();
        let e = b.add(row(2, "demo.dup")).unwrap_err();
        assert!(e.is(codes::ALREADY_REGISTERED), "got {e:?}");
        let cat = b.seal_kinds(&[1]).unwrap();
        assert_eq!(cat.len(), 1);
        assert_eq!(cat.find_kind("demo.dup"), Some(1));
        assert!(cat.get_kind(2).is_none());
    }
}
