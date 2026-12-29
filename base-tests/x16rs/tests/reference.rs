//! Expected bytes from x16rs-sys 0.1.2, the full node's C reference.
use hacash_x16rs::x16rs_hash;
use std::fmt::Write;

fn digest(rounds: i32, input: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for byte in x16rs_hash(rounds, input) {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}

#[test]
fn single_round_matches_all_reference_selectors() {
    let expected = [
        "6fe2a4b96f71518b7603e5c63702588ba816885aa1ce5908de31335e11473460",
        "e884ea60a91f9f297622392198378b7152c8bee0e3da850487db97f4cce00231",
        "32ac2268e0fb4b605c9d1f9fe63ecc9b47b0586cb2c302839034e32074f2cf73",
        "a36790bc25d563d351e45c948bf4d70ac6f1fbd287de5fe0f0fa9828fe85ad1e",
        "05088df1b1dc4582f087b77a3f616439df9fa9f922dddc832d1d71d4b4a104cb",
        "429c60d58ea8736418e2b2af6624b256cf248e95ebc2cf7860022b9e9d75788c",
        "aa542a7360d41001e9637f99802e45ac7f25ebc4c347ad11a53457f0559e1dad",
        "6e8d6a8099f40850a032c3c02e0a14fe1eb0e1c31f04a7baa572995bb0c02362",
        "a4dfb331ab14672a4fe9f8fd01fc363e12e89c5581c1a40707fc609e08ec3483",
        "dbc21fe23bbc81ba28618e50e443ea3aaa0e3dd8314e87a18b57de1bed308b2d",
        "038014b1bfd765917d2e24176461c58a8d4f57b71fc2f05d8340328c2b3cebbd",
        "7b1853770a6c9216e2443ab79c21ef7fd69adc4489fc01c3e9a9a769b45a79d4",
        "8ffce39f8b388b94a2d919f3b86a98c2ae0be48992afd515d072ea4175cf2e2c",
        "13dba0bc51214e1c0c0220486701408a27290a8759a21acab10c5ab55acb2d63",
        "9fd48d71b38253c1a68d3b64816e70410bd56889fb0afc636516da03030a22cf",
        "d90905122ad39d55d77482c6e85fcfa0bf04e0605a50271547f9ab9c549bb98f",
    ];
    for (selector, expected) in expected.iter().enumerate() {
        let mut input = [0; 32];
        input[28] = selector as u8;
        assert_eq!(&digest(1, &input), expected, "selector {selector}");
    }
}

#[test]
fn nonpositive_rounds_and_chained_rounds_match_the_reference() {
    let input = std::array::from_fn(|i| i as u8);
    assert_eq!(x16rs_hash(-1, &input), input);
    assert_eq!(x16rs_hash(0, &input), input);
    assert_eq!(
        digest(1, &input),
        "5f4b9c2bc542352be3bd684ce2228447ba14b3cf32a41b04d18b52290435cea5"
    );
    assert_eq!(
        digest(2, &input),
        "3a2c9cc8fd04cdff27ea2a0c2165244ac56086d5d892f7e332aa153d3a7043f3"
    );
    assert_eq!(
        digest(16, &input),
        "ec6112fc29434333c898d99729862319f0be2c81d315da9bf3aa90c1fb35f9d0"
    );
    assert_eq!(
        digest(32, &input),
        "ba36c690dcd5ba1c15169b896d1c79a57cf21713a6b51e23ce2abcc1f6926690"
    );
}
