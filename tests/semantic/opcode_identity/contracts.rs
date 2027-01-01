//! Strict signed deployment and readback for context-dependent instructions.
use super::*;
use engine::{
    Engine,
    memstore::MemStorage,
    receipts::{Features, ReceiptConfig},
};
use field::BytesW2;
use hvm::state::{VMStateRead, ValueSto};
use vmwire::rt::{
    CodeStuff, ContractAddrListW1, ContractAddress, ContractSto, ContractUserFunc,
    ContractUserFuncList, ValueKey,
};

fn address(f: &Fixture, n: u32) -> ContractAddress {
    ContractAddress::calculate(
        &addr(&f.payer),
        &n.into(),
        &mainnet::params::address_policy(),
    )
    .unwrap()
}

fn function(selector: u8, code: Vec<u8>) -> ContractUserFunc {
    ContractUserFunc {
        sign: [0, 0, 0, selector].into(),
        fncnf: [0x80].into(),
        code_stuff: CodeStuff {
            conf: Default::default(),
            data: BytesW2::from(code).unwrap(),
        },
        ..Default::default()
    }
}

fn deploy(f: &Fixture, nonce: u32, tag: u8, code: Option<Vec<u8>>) -> Tx {
    let mut methods = vec![];
    if let Some(code) = code {
        methods.push(function(1, code));
    }
    methods.push(function(2, op![PU8, tag, RET]));
    let mut image = ContractSto {
        userfuncs: ContractUserFuncList::from(methods).unwrap(),
        ..Default::default()
    };
    if nonce == 3 {
        image.inherit = ContractAddrListW1::from(vec![address(f, 1)]).unwrap();
        image.library = ContractAddrListW1::from(vec![address(f, 2)]).unwrap();
    }
    let d = vmwire::contract::ContractDeploy {
        protocol_cost: zhu((image.size() as u64 + 64) * 5_000_000),
        nonce: nonce.into(),
        contract: image,
        marks: Default::default(),
        construct_argv: Default::default(),
    };
    signed(
        3,
        &[&f.payer],
        &[],
        zhu(FEE),
        99,
        NOW - 100 + nonce as u64,
        vec![Act::ContractDeploy(d)],
    )
}

#[test]
fn signed_methods_and_storage() {
    let mut f = Fixture::new();
    let parent = fund(&f.chain.parent(HEIGHT - 1), addr(&f.payer), BALANCE);
    for line in include_str!("contracts.tsv").lines().skip(1) {
        let [name, stack, frame, tokens] = line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let (byte, pc, program) = assemble(name, tokens);
        verify(&test_id(byte), "BLOCK", || {
            note(format!("METHOD {frame} {pc} {stack}"));
            let direct = frame == "Main";
            let provider = if direct { None } else { Some(program.clone()) };
            let txs = [
                deploy(&f, 1, 31, None),
                deploy(&f, 2, 43, None),
                deploy(&f, 3, 17, provider),
            ];
            f.parent = f.chain.block(&parent, &txs).expect("signed deployment");
            f.list = vec![addr(&f.payer), address(&f, 3).to_addr()];
            let body = if direct {
                program.clone()
            } else {
                op![PNIL, CALLEXT, 1, 0, 0, 0, 1]
            };
            let want = expected(stack);
            let report = probe(&f, byte, &body, std::slice::from_ref(&want));
            let code = &report.frames[usize::from(!direct)];
            assert!(code.code.starts_with(&program));
            let site = code.sites.iter().find(|s| s.pc == pc).unwrap();
            assert_eq!(site.resumed.is_none(), name == "CODE_CALL");
            if byte <= 0x1c {
                let last = report.frames.last().unwrap();
                assert_eq!(last.code, op![PU8, want.extract_u128().unwrap(), RET]);
                assert_eq!(last.returned, Some(want));
            }
        });
    }
    finish();
}

pub(super) fn storage(f: &Fixture, byte: u8, s: &Snap) {
    let a = address(f, 3);
    let state = reader(s);
    let read = VMStateRead::wrap(&state);
    let key = ValueKey::from([&[0][..], a.to_addr().as_ref(), &[1]].concat());
    let value = read.ctrtkvdb(&key).unwrap();
    let status = read.ctrtstatus(&a).unwrap();
    if byte <= 0x97 {
        assert!(value.is_none());
        let mut expected = hvm::state::StatusMap::default();
        expected.set_or_remove(vec![1], Value::U8(19)).unwrap();
        assert_eq!(status.unwrap().to_status_map().unwrap(), expected);
        return;
    }
    assert!(status.is_none());
    let raw = match byte {
        0x9a => b"AxyC!D".as_slice(),
        0x9b => b"EFGH".as_slice(),
        _ => b"ABCD".as_slice(),
    };
    let expected = if byte == 0x9c {
        None
    } else {
        Some(
            ValueSto::new(
                HEIGHT,
                Value::Bytes(raw.to_vec()),
                if byte == 0x9f { 4800 } else { 2400 },
                if byte == 0x9e { 2400 } else { 0 },
            )
            .unwrap(),
        )
    };
    assert_eq!(value, expected);
}

// Collect VM logs separately from the normal full accounting receipt.
pub(super) fn log_event(f: &Fixture, byte: u8, txs: &[Tx], accepted: &Snap) {
    let features = Features::new([
        vmwire::receipt::LOG.selector(),
        vmwire::receipt::MAIN_CALL_RETURN.selector(),
    ]);
    let store = MemStorage::with_receipts(Some(ReceiptConfig {
        features,
        open_height: 0,
        keep_blocks: 4096,
    }));
    let logs = Chain {
        engine: Engine::open(mainnet::Mainnet, store).unwrap(),
        miner: f.chain.miner,
    };
    let out = logs.execute(&f.parent, txs).unwrap();
    assert_eq!(out.snapshot.id(), accepted.id());
    let events = &out.step.receipts().unwrap().transactions[1].events;
    let mut rows = events
        .iter()
        .filter(|item| item.kind == vmwire::receipt::LOG);
    let event = rows.next().unwrap();
    assert!(rows.next().is_none());
    let log = vmwire::receipt::VmLog::from_bytes(
        &event.data,
        mainnet::params::address_policy().context(),
    )
    .unwrap();
    let expected = std::array::from_fn::<_, 4, _>(|n| {
        if n <= usize::from(byte - 0x90) {
            Value::U8(n as u8 + 1)
        } else {
            Value::Nil
        }
    });
    assert_eq!(log.addr, addr(&f.payer));
    assert_eq!([log.topic0, log.topic1, log.topic2, log.topic3], expected);
    assert_eq!(log.data, Value::U8(77));
}
