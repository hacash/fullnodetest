#[cfg(test)]
#[test]
fn fitsh_host_bindings_match_mainnet() {
    let catalog = hvm::hosts::host_catalog();
    assert!(catalog.get_kind(0x0613).is_none());
    let mut kinds = std::collections::BTreeSet::new();
    for (family, defs) in [
        (Bytecode::ACTION as u8, ACTION_DEFS.as_slice()),
        (Bytecode::ACTENV as u8, ACTION_ENV_DEFS.as_slice()),
        (Bytecode::ACTVIEW as u8, ACTION_VIEW_DEFS.as_slice()),
    ] {
        for &(id, alias, ret, _) in defs {
            let kind = u16::from_be_bytes([family, id]);
            assert!(kinds.insert(kind), "duplicate binding {alias}");
            let row = catalog
                .get_kind(kind)
                .unwrap_or_else(|| panic!("missing host {alias}"));
            assert_eq!(row.ret, ret, "host return type for {alias}");
            let name = match alias {
                "block_height" => "EnvHeight".to_owned(),
                "hacd_insc_edit" => alias.to_owned(),
                _ => alias
                    .split('_')
                    .map(|word| {
                        let mut name = word.to_owned();
                        name[..1].make_ascii_uppercase();
                        name
                    })
                    .collect::<String>(),
            };
            assert_eq!(row.name, name, "host kind {kind:#06x}");
        }
    }
    assert_eq!(kinds.len(), catalog.len(), "missing FitSH binding");
}

#[cfg(test)]
#[test]
fn fitsh_host_surface_golden() {
    use ValueTy::*;
    assert_eq!(
        [
            Bytecode::ACTION as u8,
            Bytecode::ACTENV as u8,
            Bytecode::ACTVIEW as u8
        ],
        [0x00, 0x07, 0x06]
    );
    assert_eq!(
        ACTION_DEFS,
        [
            (0x01, "transfer_hac_to", Nil, 2),
            (0x0d, "transfer_hac_from", Nil, 2),
            (0x0e, "transfer_hac_from_to", Nil, 3),
            (0x0a, "transfer_sat_to", Nil, 2),
            (0x0b, "transfer_sat_from", Nil, 2),
            (0x0c, "transfer_sat_from_to", Nil, 3),
            (0x05, "transfer_hacd_single_to", Nil, 2),
            (0x07, "transfer_hacd_to", Nil, 2),
            (0x08, "transfer_hacd_from", Nil, 2),
            (0x06, "transfer_hacd_from_to", Nil, 3),
            (0x22, "hacd_insc_edit", Nil, 5),
            (0x11, "transfer_asset_to", Nil, 2),
            (0x12, "transfer_asset_from", Nil, 2),
            (0x13, "transfer_asset_from_to", Nil, 3),
        ]
    );
    assert_eq!(
        ACTION_ENV_DEFS,
        [
            (0x01, "block_height", U64, 0),
            (0x02, "tx_main_addr", Address, 0),
            (0x03, "block_author_addr", Address, 0),
            (0x04, "tx_message_num", U8, 0),
            (0x05, "tx_blob_num", U8, 0),
        ]
    );
    assert_eq!(
        ACTION_VIEW_DEFS,
        [
            (0x01, "balance_coin", Bytes, 1),
            (0x02, "balance_asset", U64, 2),
            (0x03, "balance_fungible", U64, 2),
            (0x04, "asset_meta", Bytes, 1),
            (0x05, "balance_table_check", Bool, 2),
            (0x06, "balance_fungible_batch", Bytes, 2),
            (0x09, "check_signature", Bool, 1),
            (0x0A, "sigset_count", U8, 1),
            (0x0B, "sigset_at_least", Bool, 2),
            (0x11, "hacd_insc_num", U8, 1),
            (0x12, "hacd_insc_get", Bytes, 2),
            (0x14, "hacd_owner_addrs", Bytes, 1),
            (0x15, "hacd_smelt", Bytes, 1),
            (0x16, "hacd_number_batch", Bytes, 1),
            (0x17, "hacd_visual_gene_batch", Bytes, 1),
            (0x18, "hacd_life_gene_batch", Bytes, 1),
            (0x21, "tx_message", Bytes, 1),
            (0x22, "tx_message_single", Bytes, 0),
            (0x23, "tx_blob", Bytes, 3),
            (0x24, "tx_blob_size", U16, 1),
        ]
    );
}
