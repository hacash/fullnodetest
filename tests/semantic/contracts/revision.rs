use crate::{input, meter, observer, s::*};
use base::types::TxProtocol;
use field::{Address, BytesW2, Encode};
use serde_json::{Value as Json, json};
use std::{collections::BTreeSet, path::Path};
use vmwire::rt::{
    Bytecode::*, CodeStuff, ContractAbstCall, ContractAbstCallList, ContractAddress, ContractEdit,
    ContractSto, ContractUserFunc, ContractUserFuncList,
};

macro_rules! bc { ($($code:expr),* $(,)?)=>{vec![$($code as u8),*]} }

const GETTER: u8 = 245;

fn reader_function() -> ContractUserFunc {
    ContractUserFunc {
        sign: [0, 0, 0, GETTER].into(),
        fncnf: [0x80].into(),
        code_stuff: CodeStuff {
            conf: Default::default(),
            data: BytesW2::from(bc![SGET, RET]).unwrap(),
        },
        ..Default::default()
    }
}

fn change_denial() -> ContractAbstCall {
    ContractAbstCall {
        sign: [1].into(),
        code_stuff: CodeStuff {
            conf: Default::default(),
            data: BytesW2::from(bc![PTRUE, RET]).unwrap(),
        },
        ..Default::default()
    }
}

fn update(target: Address, rev: u16, change: bool, cheap: bool) -> Act {
    let hooks = if change {
        vec![change_denial()]
    } else {
        vec![]
    };
    let edit = ContractEdit {
        new_revision: rev.into(),
        abstcalls: ContractAbstCallList::from(hooks).unwrap(),
        userfuncs: ContractUserFuncList::from(vec![reader_function()]).unwrap(),
        ..Default::default()
    };
    let price = if cheap {
        1
    } else {
        5_000_000 * edit.size() as u64
    };
    Act::ContractUpdate(vmwire::contract::ContractUpdate {
        protocol_cost: zhu(price),
        address: target,
        marks: Default::default(),
        edit,
    })
}

fn deploy(nonce: u32) -> Act {
    let contract = ContractSto {
        abstcalls: ContractAbstCallList::from(vec![change_denial()]).unwrap(),
        userfuncs: ContractUserFuncList::from(vec![reader_function()]).unwrap(),
        ..Default::default()
    };
    Act::ContractDeploy(vmwire::contract::ContractDeploy {
        nonce: nonce.into(),
        protocol_cost: zhu(5_000_000 * (contract.size() as u64 + 64)),
        marks: Default::default(),
        contract,
        construct_argv: BytesW2::from(vec![]).unwrap(),
    })
}

fn read_cells(cells: &Json, wrong: bool) -> Act {
    let mut code = vec![];
    let cells = cells.as_array().unwrap();
    assert!(!cells.is_empty());
    for (i, item) in cells.iter().enumerate() {
        let key = item[0].as_u64().unwrap();
        code.extend(bc![PU8, key, CALLEXTVIEW, 1, 0, 0, 0, GETTER]);
        let flip = u8::from(wrong && i + 1 == cells.len());
        let tag = item[1].as_u64().unwrap() as u8;
        if tag == 0 {
            code.extend(bc![TNIL, if flip == 1 { NOT } else { NOP }, AST]);
            continue;
        }
        code.extend(bc![DUP, TIS, tag, AST]);
        let n = item[2].as_u64().unwrap() ^ u64::from(flip);
        match tag {
            2 => code.extend(bc![PU8, n]),
            3 => code.extend(bc![PU16, n >> 8, n]),
            5 => {
                code.extend(bc![PBUF, 8]);
                code.extend(n.to_be_bytes());
                code.push(CU64 as u8);
            }
            _ => panic!("invalid reader tag"),
        }
        code.extend(bc![EQ, AST]);
    }
    code.push(END as u8);
    maincall(code)
}
fn tip(c: &Chain, source: &Json) -> Snap {
    let original = c
        .engine
        .decode_block(sys::Bytes::from_vec(input::bytes(&source["wire"])))
        .unwrap();
    assert_eq!(hex::encode(original.hash().as_ref()), source["hash"]);
    let (p, mut state) = input::restore(c, source, original.block().header.prev_hash, None);
    let result = c
        .engine
        .execute_block(p.clone(), &original, &c.engine.cap_strict());
    let snap = if source["outcome"] == "ACCEPT" {
        let child = result.unwrap().snapshot;
        assert_eq!(child.bind().block_hash, original.hash());
        input::project(source, &mut state);
        child
    } else {
        let err = result.err().expect("source must refuse");
        assert_eq!(format!("{err:?}"), source["error"]);
        p
    };
    assert_eq!(publication::materialize(&snap), state);
    snap
}

struct Scenario<'a> {
    chain: &'a Chain,
    signer: &'a sys::Account,
    target: Address,
    next: u16,
    change: bool,
}

impl Scenario<'_> {
    fn submit(
        &self,
        p: &Snap,
        stage: &str,
        action: Act,
        expected: &str,
        serial: u64,
    ) -> Option<Snap> {
        let action_raw = hex::encode(action.encode());
        let tx = signed(
            3,
            &[self.signer],
            &[addr(self.signer), self.target],
            zhu(10_000),
            57,
            NOW - 500 + serial,
            vec![action],
        );
        let [sign] = tx.tx().signs() else {
            panic!("unexpected signature count")
        };
        let signer = base::types::sign_address(sign, &mainnet::params::address_policy()).unwrap();
        assert_eq!(signer, addr(self.signer));
        let b = self.chain.candidate(p, std::slice::from_ref(&tx));
        let (observed, tape) = observer::observe(p.clone());
        let out = self.chain.run(&observed, &b);
        let report = meter::trace(self.chain, p, std::slice::from_ref(&tx), 0);
        let frames = report
            .frames
            .iter()
            .map(|f| {
                json!({
                    "code":hex::encode(&f.code),"pc":f.stopped_pc,
                    "result":format!("{:?}",f.returned)
                })
            })
            .collect::<Vec<_>>();
        note(format!(
            "STEP {}",
            json!({
                "stage":stage,"action":action_raw,"txid":hex::encode(tx.id().as_ref()),
                "signer":hex::encode(signer.as_ref()),"coinbase":hex::encode(b.block().txs[0].id().as_ref()),
                "frames":frames,"cost":report.cost,"events":tape.take(),
                "error":report.error.as_ref().map(|e|&e.msg)
            })
        ));
        match out {
            Ok(result) => {
                assert!(expected.is_empty(), "{stage} accepted, expected {expected}");
                assert!(report.error.is_none());
                Some(result.snapshot)
            }
            Err(msg) => {
                assert!(
                    !expected.is_empty() && msg.contains(expected),
                    "{stage} {msg} expected {expected}"
                );
                assert_eq!(report.error.unwrap().msg, msg);
                None
            }
        }
    }

    fn gate(&self, p: &Snap, stage: &str, number: u16, cheap: bool, stop: &str) -> Option<Snap> {
        self.submit(
            p,
            stage,
            update(self.target, number, self.change, cheap),
            stop,
            0,
        )
    }

    fn exercise(&self, p: &Snap, meta: &Json) {
        let child = if meta["mode"] == "deploy" {
            self.gate(p, "absent", 1, false, "does not exist");
            let nonce = meta["nonce"].as_u64().unwrap() as u32;
            let installed = self.submit(p, "reuse", deploy(nonce), "", 1).unwrap();
            self.submit(&installed, "collision", deploy(nonce), "already exists", 2);
            installed
        } else {
            for (stage, number) in [("stale", self.next - 1), ("skip", self.next + 1)] {
                self.gate(p,stage,number,false,&format!(
                    "contract revision mismatch: requested new_revision {number} but next revision must be {}",self.next
                ));
            }
            self.gate(
                p,
                "one_zhu",
                self.next,
                true,
                "below the storage fee minimum",
            );
            let stop = meta["stop"].as_str().unwrap();
            let Some(accepted) = self.gate(p, "full", self.next, false, stop) else {
                return;
            };
            accepted
        };
        let cells = &meta["cells"];
        self.submit(&child, "read", read_cells(cells, false), "", 3);
        self.submit(
            &child,
            "wrong",
            read_cells(cells, true),
            "ThrowAbort(652)",
            3,
        );
        if self.change {
            self.gate(
                &child,
                "new_authorizer",
                self.next + 1,
                false,
                "Change return error code 1",
            );
        }
    }
}

#[test]
fn revision_and_authority() {
    let issuer = account("contract issuer P");
    let auditor = account("HVM revision auditor");
    let chain = Chain::new(addr(&auditor));
    let mut seen = BTreeSet::new();
    let mut run = |r: Json| {
        let meta = &r["meta"];
        let label = meta["id"].as_str().unwrap();
        assert!(seen.insert(label.to_owned()));
        verify(&format!("REVISION.{label}"), "BLOCK", || {
            note(format!("REVISION {meta}"));
            let p = if label == "fixture" {
                fund(&chain.parent(900000), addr(&issuer), 10_000_000_000)
            } else {
                tip(&chain, &r["source"])
            };
            let target =
                Address::from(<[u8; 21]>::try_from(input::bytes(&meta["address"])).unwrap());
            if meta["mode"] == "deploy" {
                let n = meta["nonce"].as_u64().unwrap() as u32;
                assert_eq!(
                    target,
                    ContractAddress::calculate(
                        &addr(&issuer),
                        &n.into(),
                        &mainnet::params::address_policy()
                    )
                    .unwrap()
                    .to_addr()
                );
            }
            let trial = Scenario {
                chain: &chain,
                signer: if meta["issuer"] == true {
                    &issuer
                } else {
                    &auditor
                },
                target,
                next: meta["next"].as_u64().unwrap().try_into().unwrap(),
                change: meta["mode"] != "append",
            };
            trial.exercise(&p, meta);
        });
    };
    if let Some(path) = std::env::var_os("SEMANTIC_REVISION_PLAN") {
        input::read(Path::new(&path), &mut run);
    } else {
        run(
            json!({"meta":{"id":"fixture","mode":"deploy","nonce":1,"issuer":true,
            "address":"01eba5a16926fab560d8620ea0d3de62d9393caf2e","next":0,"cells":[[107,0,0]]}}),
        );
    }
    assert!(!seen.is_empty());
    finish();
}
