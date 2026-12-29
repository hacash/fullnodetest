#[cfg(test)]
mod tests {
    use super::*;

    /// Lookup walks the desc-sorted steps; every height maps to the reward
    /// of the newest step at or below it.
    #[test]
    fn reward_table_steps_lookup() {
        let table = RewardTable {
            steps: vec![(1000, 25), (500, 50), (0, 100)],
        };
        assert_eq!(table.reward_at(0).unwrap(), 100);
        assert_eq!(table.reward_at(499).unwrap(), 100);
        assert_eq!(table.reward_at(500).unwrap(), 50);
        assert_eq!(table.reward_at(999).unwrap(), 50);
        assert_eq!(table.reward_at(1000).unwrap(), 25);
        assert_eq!(table.reward_at(u64::MAX).unwrap(), 25);
    }

    /// A height below every step is a `not_found` error — no default reward
    /// (D12: values come from the table or nowhere).
    #[test]
    fn reward_table_missing_coverage_is_not_found() {
        let table = RewardTable {
            steps: vec![(100, 7)],
        };
        let e = table.reward_at(99).unwrap_err();
        assert!(e.is(codes::NOT_FOUND), "got {:?}", e);

        let empty = RewardTable::default();
        let e = empty.reward_at(0).unwrap_err();
        assert!(e.is(codes::NOT_FOUND));
    }

    /// The reward section roundtrips through the parameter table and keeps
    /// its stable name; the field-codec image roundtrips byte-exactly.
    #[test]
    fn section_roundtrips_in_param_table() {
        use base::params::ParamTable;

        let mut table = ParamTable::new();
        table
            .put(RewardTable {
                steps: vec![(10, 5), (0, 9)],
            })
            .unwrap();
        assert_eq!(
            table.get::<RewardTable>().unwrap().reward_at(10).unwrap(),
            5
        );
        assert_eq!(RewardTable::SECTION_NAME, "mint.reward");

        let table = RewardTable {
            steps: vec![(10, 5), (0, 9)],
        };
        let bytes = Encode::encode(&table);
        assert_eq!(table.size(), bytes.len());
        let (back, used) = RewardTable::decode(&bytes, ()).unwrap();
        assert_eq!(used, bytes.len());
        assert_eq!(back, table);
    }
}
