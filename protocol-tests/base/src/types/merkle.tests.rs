#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transaction_paths_match_block_roots() {
        let leaves: Vec<Hash> = (0u8..9).map(|i| Hash::from([i; 32])).collect();
        for count in 0..=leaves.len() {
            let list = &leaves[..count];
            let root = calculate_mrklroot(list);
            assert!(transaction_path(list, count).is_none());
            assert!(!verify_transaction_path(root, count, count, &[], &root));
            for (index, &leaf) in list.iter().enumerate() {
                let mut path = transaction_path(list, index).unwrap();
                assert!(verify_transaction_path(leaf, index, count, &path, &root));
                if index == 0 {
                    assert_eq!(path, calculate_mrkl_prelude_modify(list));
                }
                let wrong = Hash::from([255; 32]);
                assert!(!verify_transaction_path(wrong, index, count, &path, &root));
                assert!(!verify_transaction_path(leaf, index, count, &path, &wrong));
                path.push(wrong);
                assert!(!verify_transaction_path(leaf, index, count, &path, &root));
                path.pop();
                if !path.is_empty() {
                    path[0] = wrong;
                    assert!(!verify_transaction_path(leaf, index, count, &path, &root));
                    path.pop();
                    assert!(!verify_transaction_path(leaf, index, count, &path, &root));
                }
            }
        }
    }

    #[test]
    fn tail_cannot_use_a_phantom_right_sibling() {
        let leaves = [1, 2, 3, 4].map(|b| Hash::from([b; 32]));
        let path = transaction_path(&leaves, 2).unwrap();
        let root = calculate_mrklroot(&leaves);
        assert!(!verify_transaction_path(leaves[2], 2, 3, &path, &root));
    }
}
