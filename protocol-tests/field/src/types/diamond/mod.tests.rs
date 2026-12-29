#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visual_gene_matches_the_mint_nibble_formula() {
        let name = DiamondName::from(*b"WTYUIA");
        let mut life = [0u8; 32];
        life[31] = 0xAB;
        let gene = diamond_visual_gene(&name, &Hash::from(life));
        assert_eq!(
            gene.as_ref(),
            &[0xAB, 0x01, 0x23, 0x45, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
        );
    }

    #[test]
    fn diamond_list_rejects_duplicates() {
        // from_readable rejects duplicate diamond names
        assert!(DiamondNameListMax200::from_readable("WTYUIA,WTYUIA").is_err());
        assert!(DiamondNameListMax200::from_readable("WTYUIA,HYXYHY,WTYUIA").is_err());
        // valid: no duplicates
        assert!(DiamondNameListMax200::from_readable("WTYUIA,HYXYHY").is_ok());
        // from() rejects duplicates
        let dup = vec![DiamondName::from(*b"WTYUIA"), DiamondName::from(*b"WTYUIA")];
        assert!(DiamondNameListMax200::from(dup).is_err());

        // check() also rejects duplicates even when the list comes from raw
        // bytes (defense against manually crafted binary payloads).
        let mut raw200 = vec![2u8];
        raw200.extend_from_slice(b"WTYUIA");
        raw200.extend_from_slice(b"WTYUIA");
        assert!(DiamondNameListMax200::decode(&raw200, ()).is_err());

        let mut raw60000 = vec![0u8, 2u8];
        raw60000.extend_from_slice(b"WTYUIA");
        raw60000.extend_from_slice(b"WTYUIA");
        assert!(DiamondNameListMax60000::decode(&raw60000, ()).is_err());
    }

    #[test]
    fn diamond_list_fetch_head_keeps_fifo_order() {
        let mut list =
            DiamondNameListMax60000::from_readable("WTYUIA,HYXYHY,UETWNK,WYUKKZ").unwrap();
        let head = DiamondNameListMax200::from(list.fetch_head_list(2).unwrap()).unwrap();
        assert_eq!(head.readable(), "WTYUIAHYXYHY");
        assert_eq!(list.readable(), "UETWNKWYUKKZ");
    }

    #[test]
    fn diamond_list_from_readable_accepts_separators() {
        // comma-separated, space-separated and concatenated forms are equal
        let a = DiamondNameListMax200::from_readable("WTYUIA,HYXYHY").unwrap();
        let b = DiamondNameListMax200::from_readable("WTYUIA HYXYHY").unwrap();
        let c = DiamondNameListMax200::from_readable("WTYUIA|HYXYHY").unwrap();
        let d = DiamondNameListMax200::from_readable("WTYUIAHYXYHY").unwrap();
        assert_eq!(a, b);
        assert_eq!(a, c);
        assert_eq!(a, d);
        assert!(DiamondNameListMax200::from_readable("").is_err());
        assert!(DiamondNameListMax200::from_readable("WTYUI").is_err());
    }

    #[test]
    fn diamond_list_wire_roundtrip() {
        let list = DiamondNameListMax200::from_readable("WTYUIA,HYXYHY,UETWNK").unwrap();
        let mut buf = Vec::new();
        list.encode_to(&mut buf);
        let (back, used) = DiamondNameListMax200::decode(&buf, ()).unwrap();
        assert_eq!(used, buf.len());
        assert_eq!(back, list);
        assert_eq!(back.splitstr(), "WTYUIA,HYXYHY,UETWNK");
    }

    #[test]
    fn diamond_list_one_and_push_validate() {
        let one = DiamondNameListMax200::one(DiamondName::from(*b"WTYUIA")).unwrap();
        assert_eq!(one.length(), 1);
        assert!(one.check().is_ok());
        assert!(DiamondNameListMax200::one(DiamondName::from(*b"xxxxxx")).is_err());

        let mut list = DiamondNameListMax200::one(DiamondName::from(*b"WTYUIA")).unwrap();
        assert!(list.push(DiamondName::from(*b"WTYUIA")).is_err());
        assert!(list.push(DiamondName::from(*b"xxxxxx")).is_err());
        assert!(list.push(DiamondName::from(*b"HYXYHY")).is_ok());
        assert_eq!(list.length(), 2);
    }

    #[test]
    fn diamond_list_replace_and_append_validate() {
        let mut list = DiamondNameListMax200::one(DiamondName::from(*b"WTYUIA")).unwrap();
        assert!(list.replace(0, DiamondName::from(*b"xxxxxx")).is_err());
        assert!(list.replace(0, DiamondName::from(*b"HYXYHY")).is_ok());
        assert_eq!(list.readable(), "HYXYHY");
        assert!(list.append(vec![DiamondName::from(*b"HYXYHY")]).is_err());
        assert!(list.append(vec![DiamondName::from(*b"WTYUIA")]).is_ok());
        assert!(list.replace(0, DiamondName::from(*b"WTYUIA")).is_err());
        assert!(list.replace(1, DiamondName::from(*b"WTYUIA")).is_ok());
        assert!(list
            .append(vec![
                DiamondName::from(*b"UETWNK"),
                DiamondName::from(*b"UETWNK"),
            ])
            .is_err());
        assert_eq!(list.length(), 2);
    }

    #[test]
    fn diamond_list_drain_may_become_empty() {
        let mut list = DiamondNameListMax200::one(DiamondName::from(*b"WTYUIA")).unwrap();
        assert!(list.pop().is_some());
        assert_eq!(list.length(), 0);
        assert!(list.check().is_err());
        let mut list = DiamondNameListMax200::from_readable("WTYUIA,HYXYHY").unwrap();
        assert_eq!(list.fetch_list(2).unwrap().len(), 2);
        assert_eq!(list.length(), 0);
    }
}
