//! Signed action-tree and mainnet ledger cases. Every positive probe is itself mined.
use crate::testing::{diamonds, *};
use base::action::{ActionConf, ActionWire};
use field::{Address, Encode};
use mainnet::MainnetAction;
use serde_json::json;
use sys::Account;

mod ast;
mod hacd;
mod ledger;

const MAIN: &str = "123457";

fn account(password: &str) -> Address {
    Address::from(*Account::create_by_password(password).unwrap().address())
}

fn addr(password: &str) -> String {
    account(password).to_readable()
}

fn wire(action: MainnetAction) -> ActionData {
    ActionData::new(
        action.kind(),
        action.name(),
        json!({"wire_hex":hex::encode(action.encode())}),
    )
}

fn hac(to: &str, zhu: u64) -> ActionData {
    ActionData::new(1, "HacToTrs", json!({"to":to,"zhu":zhu}))
}

fn maincall(body: &str) -> ActionData {
    ActionData::new(
        44,
        "ContractMainCall",
        json!({"fit_body":format!("{body}\nreturn 0")}),
    )
}

fn select(min: usize, max: usize, actions: Vec<ActionData>) -> ActionData {
    ActionData::new(
        25,
        "AstSelect",
        json!({"min":min,"max":max,"actions":actions}),
    )
}

fn all(actions: Vec<ActionData>) -> ActionData {
    select(actions.len(), actions.len(), actions)
}

fn expired() -> ActionData {
    ActionData::new(0x412, "HeightScope", json!({"start":1,"end":1}))
}

fn submit(desc: &str, payer: &str, extra: &[&str], actions: Vec<ActionData>) -> TestStep {
    TestStep::SubmitTransactionMultiSig {
        description: desc.into(),
        password: payer.into(),
        extra_signers: extra.iter().map(|s| s.to_string()).collect(),
        fee: "1:248".into(),
        gas_max: 128,
        actions,
    }
}

#[derive(Default)]
struct Case(Vec<TestStep>);
impl Case {
    fn mine(&mut self, tx: TestStep) {
        self.0.extend([
            tx,
            TestStep::MintBlock {
                description: "Commit the signed transaction".into(),
            },
            TestStep::Verify {
                description: "Require the submitted ID in the committed block".into(),
                assertion: Assertion::SubmittedTxMined { offset_from_end: 0 },
            },
        ]);
    }
    fn send(&mut self, desc: &str, actions: Vec<ActionData>) {
        self.mine(submit(desc, MAIN, &[], actions));
    }
    fn check(&mut self, desc: &str, body: &str) {
        self.send(desc, vec![maincall(body)]);
    }
    fn reject(&mut self, desc: &str, tx: TestStep, error: &str) {
        self.0.push(TestStep::ExpectStepFailure {
            description: desc.into(),
            step: Box::new(tx),
            error_contains: Some(error.into()),
        });
    }
    fn register(self, r: &mut TestRegistry, id: &str, title: &str) {
        r.register(Box::new(SimpleTestCase {
            metadata: TestMetadata::new(
                id,
                title,
                title,
                TestCategory::Transfer,
                ExpectedOutcome::Success,
                TestPriority::P0,
            ),
            contracts: vec![],
            steps: self.0,
        }));
    }
    fn state(&mut self, desc: &str, mut spec: serde_json::Value) {
        spec["kind"] = json!("protocol_state");
        self.0.push(TestStep::Verify {
            description: desc.into(),
            assertion: Assertion::Custom {
                code: spec.to_string(),
            },
        });
    }
}

pub fn register(r: &mut TestRegistry) {
    ast::transfers(r);
    ast::guards(r);
    ast::ast_limits(r);
    ledger::guarded_transfers(r);
    hacd::inscription_tiers(r);
    ledger::channels(r);
    hacd::smelt(r);
    hacd::inscriptions(r);
}
