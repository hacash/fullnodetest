#[cfg(test)]
mod tests {
    use super::*;

    /// Live contract/ast kinds keep their fullnode numbers.
    #[test]
    fn kind_block_layout() {
        assert_eq!(KIND_TRANSFER_HAC_TO, 1);
        assert_eq!(KIND_TRANSFER_HACD_SINGLE_TO, 5);
        assert_eq!(KIND_AST_SELECT, 25);
        assert_eq!(KIND_AST_IF, 26);
    }
}
