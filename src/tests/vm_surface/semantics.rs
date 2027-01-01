//! Stateful execution checks. Every durable observation is made in a later
//! mined MainCall, or by querying the node for the specific log position.
use super::*;

struct Scenario {
    sources: Vec<ContractSource>,
    steps: Vec<TestStep>,
    probe: String,
}

impl Scenario {
    fn deploy(sources: Vec<ContractSource>) -> Self {
        let probe = sources.last().unwrap().name.clone();
        let mut steps = vec![];
        for source in &sources {
            steps.extend(deploy_steps(
                &source.name,
                &format!("Deploy {}", source.name),
            ));
            chain::verify_mined(&mut steps);
        }
        Self {
            sources,
            steps,
            probe,
        }
    }

    fn mine(&mut self, label: &str, body: &str) {
        chain::mint_call(
            &mut self.steps,
            &self.probe,
            label,
            format!("{body}\nreturn 0"),
        );
    }

    fn reject(&mut self, label: &str, body: &str, error: &str) {
        chain::reject_call(
            &mut self.steps,
            &self.probe,
            label,
            format!("{body}\nreturn 0"),
            error,
        );
    }

    fn advance(&mut self, blocks: u64) {
        self.steps.push(TestStep::EnsureHeightAdvance {
            description: format!("Advance {blocks} blocks before the next rent checkpoint"),
            blocks,
            password: "123457".into(),
            fee: FEE.into(),
            to: "1MzNY1oA3kfgYi75zquj3SRUPYztzXHzK9".into(),
        })
    }

    fn register(self, registry: &mut TestRegistry, id: &str, label: &str) {
        register_success(registry, id, label, label, self.sources, self.steps);
    }
}

pub(super) fn register(registry: &mut TestRegistry) {
    rent(registry);
    edit(registry);
    arguments(registry);
    score(registry);
    echo(registry);
    contexts(registry);
    deferred(registry);
}

fn rent(registry: &mut TestRegistry) {
    // One storage period is 100 blocks. A submitted call executes at tip + 1.
    let mut s = Scenario::deploy(vec![ContractSource::new(
        "RentBoundary",
        include_str!("rent.fitsh"),
    )]);
    s.mine(
        "Create live, recoverable and renewable keys",
        "assert Probe.start() == 1",
    );
    s.advance(98);
    s.mine("Last live block", "assert Probe.last_live() == 1");
    s.reject(
        "Read at first recovery block",
        "Probe.read_inactive()",
        "StorageNotActive(559)",
    );
    s.mine(
        "Check recovery and reactivate one key",
        "assert Probe.recover() == 1",
    );
    s.advance(98);
    s.mine("Final recovery block", "assert Probe.last_recovery() == 1");
    s.mine(
        "Reclaimed and renewed slots at two periods",
        "assert Probe.expired() == 1",
    );
    s.register(
        registry,
        "CHVM.RENT",
        "Exact live, recovery, renewal and reclamation heights",
    );
}

fn edit(registry: &mut TestRegistry) {
    let mut s = Scenario::deploy(vec![ContractSource::new(
        "StorageEdit",
        include_str!("edit.fitsh"),
    )]);
    s.mine(
        "Resize and patch two disjoint ranges",
        "assert Probe.seed() == 1",
    );
    s.reject(
        "Stale patch after changing both keys",
        "Probe.stale()",
        "StoragePatchExpected(562)",
    );
    s.mine(
        "Read both old values and rebuild",
        "assert Probe.rebuild() == 1",
    );
    s.mine(
        "Check replacement and untouched neighbor",
        "assert Probe.final_state() == 1",
    );
    s.register(
        registry,
        "CHVM.EDIT",
        "Storage changes, compare-and-swap rejection and recreation",
    );
}

fn arguments(registry: &mut TestRegistry) {
    let mut s = Scenario::deploy(vec![ContractSource::new(
        "BoundaryTypes",
        include_str!("arguments.fitsh"),
    )]);
    s.mine(
        "Check zero, one and three arguments and exact output cap",
        r#"
assert Probe.no_args() == 91
var n = Probe.narrow(255 as u16)
assert type_id(n) == 2
assert n == 255
var combined = Probe.join_fields(255 as u16, "mid", 513 as u32)
assert type_id(combined) == 5
assert combined == 255513
var full = Probe.expand("")
assert size(full) == 1280
assert byte(full, 1279) == 88
assert Probe.clean() == 1
"#,
    );
    for (label, body, expected) in [
        (
            "Narrowing argument overflow",
            "Probe.narrow(256 as u16)",
            "CallArgvTypeFail(332): cannot cast U16(256) to U8",
        ),
        (
            "Wrong parameter count",
            "Probe.join_fields(1, 2)",
            "CallArgvTypeFail(332): param length invalid: expected 3 but got 2",
        ),
        (
            "Wrong parameter type",
            "Probe.narrow(\"bad\")",
            "CallArgvTypeFail(332): expected U8 but got Bytes",
        ),
        (
            "Result narrowing overflow",
            "Probe.return_byte(256 as u16)",
            "CallArgvTypeFail(332): check output failed",
        ),
        (
            "Oversize bytes",
            "Probe.expand(\"Y\")",
            "OutOfValueSize(409)",
        ),
    ] {
        s.reject(label, &format!("Probe.mark()\n{body}"), expected);
        s.mine(
            "Rejected call left no marker",
            "assert Probe.clean() == 1\nassert Probe.return_byte(255 as u16) == 255",
        );
    }
    s.register(
        registry,
        "CHVM.ARGS",
        "Argument packing, narrowing, return types and value cap",
    );
}

fn score(registry: &mut TestRegistry) {
    let source = ContractSource::new(
        "ScoreKernel",
        r#"
pragma fitsh 1.0.0
contract ScoreKernel {
    function rv64im score_sum(input: bytes) -> bytes
    function external calculate(input: bytes) -> bytes {
        var score = self::score_sum(input)
        assert size(score) == 8
        return score
    }
    function external record(input: bytes) -> bytes {
        storage_new("started", "yes", 100)
        return self.calculate(input)
    }
    function external clean() -> bool {
        return storage_load("started") is nil
    }
}
"#,
    )
    .with_rv64im_kernel(
        "score_sum",
        crate::tests::hacds_defi_4000::SCORE_SUM_HCF1.to_vec(),
    );
    let mut s = Scenario::deploy(vec![source]);
    // AAAAAA = 200, number 1 = 50, zero gene style = 250. The second
    // record has six distinct letters, number 12 = 25 and shape 03 = 50 + 20.
    s.mine("Zero, one and two records with column-major payloads", r#"
assert Probe.calculate("") == 0x0000000000000000
var one = 0x0000000000000001
var twelve = 0x000000000000000c
var gene = 0x00000000000000000000
assert Probe.calculate("AAAAAA" ++ one ++ gene) == 0x00000000000001f4
assert Probe.calculate("AAAAAAWTYUIA" ++ one ++ twelve ++ gene ++ 0x03000000000000000000) == 0x0000000000000253
"#);
    s.reject(
        "23 bytes trigger the score kernel trap",
        r#"Probe.record("12345678901234567890123")"#,
        "CalcTrap(801)",
    );
    s.mine(
        "Kernel trap rolled back the prior storage write",
        r#"
assert Probe.clean()
assert Probe.record("") == 0x0000000000000000
assert Probe.clean() == false
"#,
    );
    s.mine("Kernel result committed", "assert Probe.clean() == false");
    s.register(
        registry,
        "CHVM.RV64",
        "RV64 score bytes, malformed input trap and rollback",
    );
}

fn contexts(registry: &mut TestRegistry) {
    let base = ContractSource::new(
        "CtxBase",
        &simple_contract("CtxBase", "function pick() -> u64 { return 30 }"),
    );
    let peer = ContractSource::new("CtxPeer", include_str!("peer.fitsh"));
    let host = ContractSource::new("CtxHost", include_str!("host.fitsh"));
    let mut s = Scenario::deploy(vec![base, peer, host]);
    s.mine(
        "Ext edit, view and pure calls, then splice into the host",
        r#"
assert Probe.enter({{CtxPeer}}) == 1
Probe.run_splice()
assert Probe.read_both() == 1
"#,
    );
    s.mine(
        "Host and peer persist distinct values but no temporary data",
        "assert Probe.read_both() == 1\nassert Probe.fresh() == 1",
    );
    for (label, call) in [
        ("Deny a write in View mode", "Probe.illegal_view()"),
        ("Deny a write in Pure mode", "Probe.illegal_pure()"),
    ] {
        s.reject(label, call, "InstDisabled(222)");
        s.mine(
            "Both storage contexts survived the rejected edit",
            "assert Probe.read_both() == 1",
        );
    }
    s.register(
        registry,
        "CHVM.CONTEXT",
        "Dispatch anchors, storage contexts, global and contract memory",
    );
}

fn deferred(registry: &mut TestRegistry) {
    let mut s = Scenario::deploy(vec![ContractSource::new(
        "LogDrain",
        include_str!("log_drain.fitsh"),
    )]);
    s.reject(
        "Reject after the second deferred callback starts",
        "transfer_hac_to(address_ptr(1), zhu_to_hac(2 as u64))",
        "ThrowAbort(652): VM return failed: 741",
    );
    s.mine(
        "Failed callback reverted its entire transaction",
        r#"
assert Probe.order() == 0
assert hac_to_zhu(buf_left_drop(12, balance_coin({{LogDrain}}))) == 0
"#,
    );
    assert_log_end(&mut s, 0);
    s.mine(
        "Register two cleanup callbacks and emit four events",
        r#"
transfer_hac_to(address_ptr(1), zhu_to_hac(1 as u64))
assert Probe.order() == 3
"#,
    );
    // Query the only user transaction in this block. Log position and
    // transaction index are distinct fields on the node API.
    for index in 0..4 {
        let mut topics = [None, None, None, None];
        for (slot, topic) in topics.iter_mut().take(index + 1).enumerate() {
            *topic = Some(hex::encode(format!("t{slot}")));
        }
        let [topic0, topic1, topic2, topic3] = topics;
        s.steps.push(TestStep::QueryContractLogs {
            description: format!("Check LOG{} origin and topics", index + 1),
            height: None,
            height_delta: None,
            index,
            address: Some("{{LogDrain}}".into()),
            topic0,
            topic1,
            topic2,
            topic3,
        });
        for substring in [
            format!("\"data\":\"{}\"", hex::encode(format!("d{index}"))),
            format!("\"index\":{index}"),
            "\"tx_index\":1".to_string(),
        ] {
            check_field(&mut s, substring);
        }
    }
    assert_log_end(&mut s, 4);
    s.mine(
        "Read persisted callback order and check scope cleanup",
        r#"
assert Probe.order() == 321
assert Probe.fresh() == 1
assert hac_to_zhu(buf_left_drop(12, balance_coin({{LogDrain}}))) == 1
"#,
    );
    assert_log_end(&mut s, 0);
    s.register(
        registry,
        "CHVM.DEFER",
        "Deferred LIFO, callback rollback and exact LOG1 to LOG4 receipts",
    );
}

fn check_field(s: &mut Scenario, substring: String) {
    s.steps.push(TestStep::Verify {
        description: format!("Require receipt field {substring}"),
        assertion: Assertion::ReturnContains { substring },
    });
}

fn assert_log_end(s: &mut Scenario, index: usize) {
    s.steps.push(TestStep::QueryContractLogs {
        description: format!("No additional events at log index {index}"),
        height: None,
        height_delta: None,
        index,
        address: None,
        topic0: None,
        topic1: None,
        topic2: None,
        topic3: None,
    });
    check_field(s, "\"available\":true".into());
    check_field(s, "\"end\":true".into());
}

fn echo(registry: &mut TestRegistry) {
    let source = ContractSource::new(
        "EchoKernel",
        r#"
pragma fitsh 1.0.0
contract EchoKernel {
    function rv64im echo(data: bytes) -> bytes { return data }
    function external run(data: bytes) -> bytes {
        return self::echo(data)
    }
}
"#,
    );
    let mut s = Scenario::deploy(vec![source]);
    // Keep the three calls in separate transactions for receipt-level costs.
    for len in [15, 16, 17] {
        let data = hex::encode((0..len).map(|i| 0x80 + i).collect::<Vec<u8>>());
        s.mine(&format!("Echo {len} bytes"), &format!(
            "var out = Probe.run(0x{data})\nassert type_id(out) == 8\nassert size(out) == {len}\nassert out == 0x{data}"
        ));
    }
    s.register(
        registry,
        "CHVM.ECHO",
        "RV64 input and output at a 16-byte resource boundary",
    );
}
