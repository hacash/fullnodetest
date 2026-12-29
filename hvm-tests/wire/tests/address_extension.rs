use field::{Address, Decode, Encode, Uint4};
use vmwire::rt::{create_scriptmh_addr, ContractAddress};
use vmwire::{ChainPolicy, Signer, VmAddressPolicy, VmPolicy, VmPolicyExt};

struct Tagged(u8);
impl Tagged {
    fn wrap(&self, tag: u8, body: [u8; 20]) -> Address {
        let mut raw = [13; 21];
        raw[1..].copy_from_slice(&body);
        raw[1] = tag;
        Address::from(raw)
    }
}
impl VmAddressPolicy for Tagged {
    fn identity(&self) -> [u8; 32] {
        [self.0; 32]
    }
    fn is_contract(&self, a: &Address) -> bool {
        a.as_array()[1] == self.0
    }
    fn is_scriptmh(&self, a: &Address) -> bool {
        a.as_array()[1] == self.0 ^ 1
    }
    fn derive_contract(&self, body: [u8; 20]) -> Address {
        self.wrap(self.0, body)
    }
    fn derive_script(&self, body: [u8; 20]) -> Address {
        self.wrap(self.0 ^ 1, body)
    }
}

#[test]
fn same_version_different_payload_rules_coexist() {
    let first = VmPolicy::Custom(std::sync::Arc::new(Tagged(42)));
    let second = VmPolicy::Custom(std::sync::Arc::new(Tagged(43)));
    let chain = ChainPolicy::from_bits((1 << 13) | (1 << 14), Signer::Version(14)).unwrap();
    let payer = Address::from([14; 21]);
    let nonce = Uint4::from(37);
    assert!(chain.vm().is_err());
    assert!(ContractAddress::calculate(&payer, &nonce, &chain).is_err());
    assert!(create_scriptmh_addr([7; 20], &chain).is_err());
    let a = first.clone().bind(chain.clone()).unwrap();
    let original = a.context();
    let b = second.bind(a.clone()).unwrap();
    let old_addr = ContractAddress::calculate(&payer, &nonce, &a).unwrap();
    assert!(ContractAddress::decode(&old_addr.encode(), original).is_ok());
    assert!(ContractAddress::decode(&old_addr.encode(), b.context()).is_err());
    assert_ne!(a, b);
    assert_ne!(a.identity(), b.identity());
    assert_ne!(a.identity(), chain.identity());
    for (p, other) in [(&a, &b), (&b, &a), (&a, &b)] {
        let c = ContractAddress::calculate(&payer, &nonce, p).unwrap();
        let script = create_scriptmh_addr([7; 20], p).unwrap();
        assert_eq!(c.version(), script.version());
        assert!(p.is_contract(&c.to_addr()) && !p.is_contract(&script));
        assert!(other.is_contract(&script) && other.is_scriptmh(&c.to_addr()));
        assert!(ContractAddress::decode(&c.encode(), other.context()).is_err());
        assert!(ContractAddress::decode(&c.encode(), p.context()).is_ok());
        assert!(p.is_signer(&payer));
    }
    let narrow = first
        .bind(ChainPolicy::from_bits(1 << 14, Signer::Version(14)).unwrap())
        .unwrap();
    assert!(narrow.derive_script([0; 20]).is_err());
    assert!(narrow.derive_contract([0; 20]).is_err());
    assert!(VmPolicy::bind_versions(chain.clone(), 13, 15).is_none());
    assert!(VmPolicy::bind_versions(chain, 14, 14).is_some());
}
