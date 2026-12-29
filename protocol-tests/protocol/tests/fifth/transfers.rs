use super::{name, Batch};
use base::corestate::*;
use base::state::{LayeredState, MemState, StateLayer, StateRead};
use field::{Address, Amount, DiamondNumber, DiamondSto, Uint12};
use std::sync::{Arc, Mutex};
use sys::Ret;

pub(super) fn addr(version: u8, id: u8) -> Address {
    let mut b = [id; 21];
    b[0] = version;
    Address::from(b)
}

#[derive(Debug, PartialEq)]
enum Op {
    Read(Vec<u8>),
    Set(Vec<u8>, Vec<u8>),
    Del(Vec<u8>),
}

struct Trace {
    state: LayeredState,
    log: Mutex<Vec<Op>>,
}
impl Trace {
    fn new() -> Self {
        Self {
            state: LayeredState::new(Arc::new(MemState::new(
                chain_policy::ChainPolicy::from_bits(
                    fixtures::ADDRESS_VERSIONS,
                    chain_policy::Signer::ReservedLow32(0),
                )
                .unwrap()
                .context(),
            ))),
            log: Mutex::default(),
        }
    }
    fn take(&mut self) -> Vec<Op> {
        std::mem::take(self.log.get_mut().unwrap())
    }
}
impl StateRead for Trace {
    fn decode_context(&self) -> chain_policy::DecodeContext<'_> {
        self.state.decode_context()
    }
    fn get(&self, k: &[u8]) -> Ret<Option<Vec<u8>>> {
        self.log.lock().unwrap().push(Op::Read(k.to_vec()));
        self.state.get(k)
    }
}
impl StateLayer for Trace {
    fn set(&mut self, k: &[u8], v: Vec<u8>) {
        self.log
            .get_mut()
            .unwrap()
            .push(Op::Set(k.to_vec(), v.clone()));
        self.state.set(k, v)
    }
    fn del(&mut self, k: &[u8]) {
        self.log.get_mut().unwrap().push(Op::Del(k.to_vec()));
        self.state.del(k)
    }
}

// Compare errors and all intermediate reads/writes before rolling back.
fn compare(
    mut st: Trace,
    old: impl FnOnce(&mut Trace) -> Ret<Vec<u8>>,
    new: impl FnOnce(&mut Trace) -> Ret<Vec<u8>>,
) -> (Ret<Vec<u8>>, Vec<Op>) {
    st.take();
    let cp = st.state.push();
    let expected = old(&mut st);
    let log = st.take();
    st.state.discard_to(cp).unwrap();
    let cp = st.state.push();
    let result = new(&mut st);
    let actual = st.take();
    assert_eq!(result, expected);
    assert_eq!(actual, log);
    st.state.discard_to(cp).unwrap();
    (result, actual)
}

#[test]
fn diamond_endpoints_are_checked_after_the_list_before_any_read() {
    let a = addr(0, 1);
    let bad = addr(8, 1);
    let mut empty = Batch::one(name(0)).unwrap();
    empty.pop();
    let batch = Batch::one(name(0)).unwrap();
    for (from, to, list, msg) in [
        (bad, bad, &empty, "diamonds quantity cannot be zero"),
        (bad, addr(9, 2), &batch, "address version 8 not supported"),
        (a, bad, &batch, "address version 8 not supported"),
        (a, a, &batch, "cannot transfer to self"),
    ] {
        let mut st = Trace::new();
        let e = hacd_transfer(&mut st, &from, &to, list, true).unwrap_err();
        assert_eq!(e, sys::Error::fault(msg));
        if list.length() > 0 {
            assert_eq!(hacd_move_one_diamond(&mut st, &from, &to, &name(0)), Err(e));
        }
        assert!(st.take().is_empty());
    }
    let mut st = Trace::new();
    assert_eq!(
        check_diamond_status(&mut st, &bad, &name(0))
            .unwrap_err()
            .msg,
        "address version 8 not supported"
    );
    assert!(st.take().is_empty());
}

#[test]
fn diamond_batch_matches_sequential_moves_even_on_partial_failure() {
    let (from, to) = (addr(0, 1), addr(0, 2));
    let list = Batch::from((0..3).map(name).collect()).unwrap();
    for form in [false, true] {
        for fault in [
            "ok",
            "missing",
            "mortgaged",
            "wrong_owner",
            "malformed",
            "no_index",
            "low_count",
        ] {
            for pos in 0..3 {
                let mut st = Trace::new();
                let count = DiamondNumber::from(if fault == "low_count" { 2u32 } else { 3 });
                hacd_add(&mut st, &from, &count).unwrap();
                for i in 0..3 {
                    if form && fault != "no_index" {
                        diamond_owned_push_one(&mut st, &from, &name(i)).unwrap();
                    }
                    if i == pos && fault == "missing" {
                        continue;
                    }
                    let item = DiamondSto {
                        status: if i == pos && fault == "mortgaged" {
                            field::Uint1::from(2)
                        } else {
                            DIAMOND_STATUS_NORMAL
                        },
                        address: if i == pos && fault == "wrong_owner" {
                            to
                        } else {
                            from
                        },
                        prev_engraved_height: Default::default(),
                        inscripts: Default::default(),
                    };
                    CoreState::wrap(&mut st).diamond_set(&name(i), &item);
                    if i == pos && fault == "malformed" {
                        st.set(&diamond_key(&name(i)), vec![1]);
                    }
                }
                let (res, ops) = compare(
                    st,
                    |s| {
                        let n = DiamondNumber::from(list.check()? as u32);
                        for d in list.as_list() {
                            hacd_move_one_diamond(s, &from, &to, d)?;
                        }
                        if form {
                            diamond_owned_move(s, &from, &to, &list)?;
                        }
                        hacd_sub(s, &from, &n)?;
                        hacd_add(s, &to, &n)?;
                        Ok(vec![])
                    },
                    |s| hacd_transfer(s, &from, &to, &list, form),
                );
                assert_eq!(res.is_ok(), fault == "ok" || (fault == "no_index" && !form));
                if matches!(fault, "missing" | "mortgaged" | "wrong_owner" | "malformed") {
                    assert_eq!(ops.len(), pos * 2 + 1);
                    assert_eq!(
                        ops.last(),
                        Some(&Op::Read(diamond_key(&name(pos)).to_vec()))
                    );
                    let err = res.unwrap_err();
                    assert_eq!(
                        err.is_revert(),
                        matches!(fault, "mortgaged" | "wrong_owner")
                    );
                }
            }
        }
    }
}

#[test]
fn hac_nonself_keeps_debit_credit_burn_order_and_prior_writes() {
    let from = addr(0, 1);
    for to in [addr(0, 2), addr(1, 3), addr(9, 4), BLACKHOLE_ADDR] {
        for fault in ["ok", "short", "corrupt", "burn_overflow"] {
            let mut st = Trace::new();
            let amount = Amount::zhu(2);
            hac_add(
                &mut st,
                &from,
                &Amount::zhu(if fault == "short" { 1 } else { 10 }),
            )
            .unwrap();
            if fault == "corrupt" {
                st.set(&balance_key(&to), vec![0]);
            }
            if to == BLACKHOLE_ADDR {
                diamond_owned_push_one(&mut st, &to, &name(1)).unwrap();
                if fault == "burn_overflow" {
                    let total = BaseTotal {
                        blackhole_hac_burn_238: Uint12::from_checked((1u128 << 96) - 1).unwrap(),
                        ..Default::default()
                    };
                    CoreState::wrap(&mut st).set_base_total(&total);
                }
            }
            let (res, ops) = compare(
                st,
                |s| {
                    hac_sub(s, &from, &amount)?;
                    hac_add(s, &to, &amount)
                },
                |s| hac_transfer(s, &from, &to, &amount, false),
            );
            let debited = ops
                .iter()
                .any(|op| matches!(op,Op::Set(k,_) if k==&balance_key(&from)));
            assert_eq!(debited, fault != "short");
            if fault == "short" {
                assert!(res.unwrap_err().is_revert());
            } else if !to
                .is_supported_by(field::AddressPolicy::new(fixtures::ADDRESS_VERSIONS).unwrap())
                || fault == "corrupt"
                || (to == BLACKHOLE_ADDR && fault == "burn_overflow")
            {
                assert!(res.is_err());
            } else {
                res.unwrap();
            }
        }
    }
}

#[test]
fn hac_amount_checks_keep_public_and_self_transfer_rules() {
    let (a, b) = (addr(0, 1), addr(0, 2));
    let mut system = [0u8; 21];
    system[20] = 1;
    let mut st = Trace::new();
    for amount in [Amount::zero(), Amount::from("-1:238").unwrap()] {
        let e = hac_sub(&mut st, &a, &amount).unwrap_err();
        assert!(e.msg.contains("not positive"));
        assert_eq!(hac_add(&mut st, &a, &amount), Err(e.clone()));
        assert_eq!(hac_transfer(&mut st, &a, &b, &amount, true), Err(e.clone()));
        assert_eq!(hac_transfer(&mut st, &a, &a, &amount, false), Err(e));
        hac_transfer(&mut st, &a, &a, &amount, true).unwrap();
        assert!(
            hac_transfer(&mut st, &a, &Address::from(system), &amount, true)
                .unwrap_err()
                .msg
                .contains("system address")
        );
        let contract = addr(1, 9);
        assert!(hac_transfer(&mut st, &contract, &contract, &amount, true)
            .unwrap_err()
            .msg
            .contains("non-privkey"));
        assert!(st.take().is_empty());
    }
}
