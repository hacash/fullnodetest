#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_is_non_empty_and_structurally_shaped() {
        assert!(SDK_GOLDEN_SEED_JSON.starts_with("{\n  \"vectors\""));
        assert!(SDK_GOLDEN_SEED_JSON.ends_with("}\n"));
        // 26 vectors, one `wire` object each. Vector names plus the asset
        // metadata "name" field make 27 occurrences of `"name":`.
        assert_eq!(SDK_GOLDEN_SEED_JSON.matches("\"wire\":").count(), 26);
        assert_eq!(SDK_GOLDEN_SEED_JSON.matches("\"name\":").count(), 27);
        // Every vector shares the five transaction-level field names.
        assert_eq!(SDK_GOLDEN_SEED_JSON.matches("\"tx_type\":").count(), 26);
        assert_eq!(SDK_GOLDEN_SEED_JSON.matches("\"main\":").count(), 26);
        assert_eq!(SDK_GOLDEN_SEED_JSON.matches("\"fee\":").count(), 26);
        assert_eq!(SDK_GOLDEN_SEED_JSON.matches("\"timestamp\":").count(), 26);
        assert_eq!(SDK_GOLDEN_SEED_JSON.matches("\"gas_max\":").count(), 26);
        // 26 top-level action arrays plus the nested one inside raw_ast_select.
        assert_eq!(SDK_GOLDEN_SEED_JSON.matches("\"actions\":").count(), 27);
    }
}
