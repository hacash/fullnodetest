#[cfg(test)]
#[test]
fn runtime_order_and_call_policies() {
    let mut rows = host_specs().iter();
    for (policy, kinds) in [
        (
            ExtPolicy::TopOnly,
            &[1, 13, 14, 10, 11, 12, 17, 18, 19, 5, 6, 7, 8, 34][..],
        ),
        (ExtPolicy::Any, &[0x701, 0x702, 0x703, 0x704, 0x705]),
        (
            ExtPolicy::ViewOnly,
            &[
                0x601, 0x602, 0x603, 0x604, 0x605, 0x606, 0x609, 0x60a, 0x60b, 0x611, 0x612, 0x613,
                0x614, 0x615, 0x616, 0x617, 0x618, 0x621, 0x622, 0x623, 0x624,
            ],
        ),
    ] {
        for &kind in kinds {
            let row = rows.next().expect("missing runtime host");
            assert_eq!((row.kind, row.policy), (kind, policy));
        }
    }
    assert!(rows.next().is_none());
}

#[cfg(test)]
impl HostTable {
    #[cfg(all(test, feature = "builtin"))]
    pub(crate) fn fixture(bridge: impl TestBridge + 'static) -> Self {
        Self(Hosts::Test(Box::new(bridge)))
    }
}
