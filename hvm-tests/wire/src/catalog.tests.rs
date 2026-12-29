#[cfg(test)]
mod tests {
    use super::*;
    use sys::{Error, OriginClass};

    fn registry_fault(domain: &'static OriginClass, message: &str) -> Error {
        Error::fault(message).with_origin_class(domain)
    }

    const DUPLICATE: &OriginClass = &OriginClass {
        origin: 15,
        class: "already_registered",
    };

    #[test]
    fn missing_kind_retains_registry_error() {
        let error = HostCatalogBuilder::new().seal_kinds(&[0x1234]).unwrap_err();
        let expected = registry_fault(
            &OriginClass {
                origin: 14,
                class: "missing_registry_entry",
            },
            "host catalog missing required row kind 0x1234",
        );
        assert_eq!(error, expected);
        assert_eq!(error.class(), Some("missing_registry_entry"));
        assert!(error.is(codes::MISSING_REGISTRY_ENTRY));
    }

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
        assert_eq!(
            e,
            registry_fault(DUPLICATE, "host row 1 (demo.other) already registered")
        );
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
        assert_eq!(
            e,
            registry_fault(
                DUPLICATE,
                "host row name demo.dup already registered (id 1)"
            )
        );
        assert!(e.is(codes::ALREADY_REGISTERED), "got {e:?}");
        let cat = b.seal_kinds(&[1]).unwrap();
        assert_eq!(cat.len(), 1);
        assert_eq!(cat.find_kind("demo.dup"), Some(1));
        assert!(cat.get_kind(2).is_none());
    }
}
