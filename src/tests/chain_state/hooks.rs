//! Asset hooks may reject a single AST leaf. Keep the obligation observable:
//! each callback writes before rejection, and only the fallback may commit.
use super::*;
use crate::testing::diamonds;

fn tx(actions: Vec<ActionData>) -> TestStep {
    TestStep::SubmitTransaction {
        description: "Execute typed status probes".into(),
        password: "123457".into(),
        fee: "1:248".into(),
        gas_max: 255,
        actions,
    }
}

fn first(actions: Vec<ActionData>) -> ActionData {
    ActionData::new(25, "AstSelect", json!({"min":1,"max":1,"actions":actions}))
}

fn inbound(probe: &str, name: &str) -> Vec<ActionData> {
    vec![
        ActionData::new(1, "HacToTrs", json!({"to":probe,"zhu":57})),
        ActionData::new(10, "SatToTrs", json!({"to":probe,"satoshi":57})),
        ActionData::new(
            17,
            "AssetToTrs",
            json!({"to":probe,"serial":1001,"amount":57}),
        ),
        ActionData::new(7, "DiaToTrs", json!({"to":probe,"diamonds":name})),
    ]
}

fn hooks(r: &mut TestRegistry, permit: bool) {
    let (id, probe, hook) = if permit {
        ("SELF.PERMIT.1", "PermitProbe", "Permit")
    } else {
        ("SELF.PAYABLE.1", "PayableProbe", "Payable")
    };
    let mut source = format!("pragma fitsh 1.0.0\ncontract {probe} {{\n");
    for (suffix, args) in [
        ("HAC", "amount: bytes"),
        ("SAT", "amount: u64"),
        ("Asset", "serial: u64, amount: u64"),
        ("HACD", "count: u32, names: bytes"),
    ] {
        if permit {
            source += &format!("abstract Payable{suffix}(who: address, {args}) {{ return 0 }}\n");
        }
        source += &format!(
            r#"
abstract {hook}{suffix}(who: address, {args}) {{
    storage_new("leak", "unexpected", 100)
    return true
}}
"#
        );
    }
    source += r#"
function external ircode clean() -> bool { return storage_load("leak") is nil }
}
"#;
    let marker = field::Address::from(*sys::Account::create_by_password(id).unwrap().address())
        .to_readable();
    let target = format!("{{{{{probe}}}}}");
    let diamond = diamonds::next();
    register_probe(
        r,
        id,
        probe,
        &source,
        "Four independent hook reverts keep assets and storage unchanged",
        |steps| {
            let mut leaves = if permit {
                commit(steps, tx(inbound(&target, diamond)));
                vec![
                    ActionData::new(13, "HacFromTrs", json!({"from":target,"zhu":57})),
                    ActionData::new(11, "SatFromTrs", json!({"from":target,"satoshi":57})),
                    ActionData::new(
                        18,
                        "AssetFromTrs",
                        json!({"from":target,"serial":1001,"amount":57}),
                    ),
                    ActionData::new(8, "DiaFromTrs", json!({"from":target,"diamonds":diamond})),
                ]
            } else {
                inbound(&target, diamond)
            };
            leaves.push(ActionData::new(
                1,
                "HacToTrs",
                json!({"to":marker,"zhu":13}),
            ));
            commit(steps, tx(vec![first(leaves)]));
            let n = if permit { 57 } else { 0 };
            let owner = if permit { "sink" } else { "tx_main_addr()" };
            commit(
                steps,
                call(
                    probe,
                    format!(
                        r#"
var sink = {target}
assert P.clean()
assert hac_to_zhu(buf_left_drop(12, balance_coin({marker}))) == 13
assert hac_to_zhu(buf_left_drop(12, balance_coin(sink))) == {n}
assert balance_fungible(sink,u64_to_fold64(2)) == {n}
assert balance_asset(sink,u64_to_fold64(1001)) == {n}
assert hacd_owner_addrs(0x01 ++ "{diamond}") == {owner}
return 0
"#
                    ),
                ),
            );
        },
    );
}

fn statuses(r: &mut TestRegistry) {
    let main = |value: &str| {
        ActionData::new(
            44,
            "ContractMainCall",
            json!({"fit_body":format!("return {value}")}),
        )
    };
    let marker = field::Address::from(
        *sys::Account::create_by_password("status-marker")
            .unwrap()
            .address(),
    )
    .to_readable();
    let pay = || ActionData::new(1, "HacToTrs", json!({"to":marker,"zhu":41}));
    let mut steps = vec![];
    for (value, error) in [
        ("1 as u8", "return error code 1"),
        ("1 as u16", "return error code 1"),
        ("1 as u32", "return error code 1"),
        ("1 as u64", "return error code 1"),
        ("1 as u128", "return error code 1"),
        ("0x0001", "return error bytes 0x0001"),
    ] {
        steps.push(reject(tx(vec![first(vec![main(value), pay()])]), error));
    }
    let mut actions: Vec<_> = [
        "nil",
        "false",
        "0 as u8",
        "0 as u16",
        "0 as u32",
        "0 as u64",
        "0 as u128",
        "0x0000",
    ]
    .into_iter()
    .map(main)
    .collect();
    actions.push(first(vec![main("true"), pay()]));
    commit(&mut steps, tx(actions));
    steps.push(TestStep::Verify {
        description: "Only the bool true fallback paid the marker".into(),
        assertion: Assertion::BalanceEquals {
            address: marker.clone(),
            asset: "hac".into(),
            expected: "41:240".into(),
        },
    });
    commit(
        &mut steps,
        tx(vec![main(&format!(
            "hac_to_zhu(buf_left_drop(12, balance_coin({marker}))) - (41 as u64)"
        ))]),
    );
    r.register(Box::new(SimpleTestCase {
        metadata: TestMetadata::new(
            "SELF.STATUS.1",
            "Entry status type matrix",
            "Every zero scalar succeeds, only boolean true is caught",
            TestCategory::EdgeCase,
            ExpectedOutcome::Success,
            TestPriority::P0,
        ),
        steps,
        contracts: vec![],
    }));
}

pub(super) fn register(r: &mut TestRegistry) {
    hooks(r, false);
    hooks(r, true);
    statuses(r);
}
