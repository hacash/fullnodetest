#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write as _;

    fn hex(b: &[u8]) -> String {
        let mut s = String::new();
        for x in b {
            let _ = write!(s, "{:02x}", x);
        }
        s
    }

    #[test]
    fn sha3_256_known_vectors() {
        // NIST / reference sha3-256 vectors for the empty string and "abc".
        assert_eq!(
            hex(&calculate_hash("")),
            "a7ffc6f8bf1ed76651c14756a061d662f580ff4de43b49fa82d80a4b80f8434a"
        );
        assert_eq!(
            hex(&calculate_hash("abc")),
            "3a985da74fe225b2045c172d6bd390bd855f086e3e9d525b46bfe24511431532"
        );
    }

    #[test]
    fn sha2_256_known_vectors() {
        assert_eq!(
            hex(&sha2_256("abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
