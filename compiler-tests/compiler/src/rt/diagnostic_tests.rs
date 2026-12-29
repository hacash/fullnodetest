use super::*;
use crate::action::P2shTool;
use crate::contract::Func;
use field::*;
use sys::Ret;

fn rejects<T>(res: Ret<T>, fragment: &str) {
    let err = res.err().expect("invalid input accepted").to_string();
    assert!(err.contains(fragment), "expected {fragment:?}, got {err:?}");
}

#[test]
fn invalid_tree_and_proof_boundaries() {
    rejects(
        P2shTool::build_canonical_tree(vec![], &crate::test_address_policy()),
        "leaf specs cannot be empty",
    );
    let tree = |boxes| {
        P2shTool::build_canonical_tree_shared_libs(
            Default::default(),
            CodeConf::default(),
            boxes,
            &crate::test_address_policy(),
        )
    };
    rejects(tree(vec![]), "lockbox list cannot be empty");
    let bx = BytesW2::from(vec![1]).unwrap();
    rejects(tree(vec![bx.clone(), bx.clone()]), "duplicate leaf hash");
    let single = tree(vec![bx]).unwrap();
    single.proof_for_index(0).unwrap();
    rejects(single.proof_for_index(1), "leaf index 1 overflow (len=1)");
}

#[test]
fn invalid_function_and_kernel_boundaries() {
    use crate::calc::container::CalcContainer;
    rejects(Func::new(""), "name cannot be empty");
    rejects(Func::new("Add"), "name 'Add' cannot start with uppercase");
    let cap = SpaceCap::new(0);
    let attach = |i, o, tail| {
        let mut bytes = CalcContainer::from_code(
            0,
            64,
            crate::calc::container::CODE_BASE as u32,
            vec![0x73, 0, 0, 0],
            i,
            o,
        )
        .encode()
        .unwrap();
        if tail {
            bytes.push(1);
        }
        Func::new("add")
            .unwrap()
            .rv64im_container_bytes_with_cap(bytes, &cap)
    };
    rejects(attach(1, 1, true), "calc container trailing bytes");
    rejects(
        attach((cap.call_data_size + 1).try_into().unwrap(), 1, false),
        "input_max exceeds call_data_size",
    );
    rejects(
        attach(1, (cap.value_size + 1).try_into().unwrap(), false),
        "output_max exceeds HVM value_size",
    );
}
