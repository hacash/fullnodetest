use super::*;
use crate::testing::contracts::vm_ir_ops_contract;

const CONTRACT: &str = "VmIrOps";

fn contract() -> Vec<ContractSource> {
    vec![make_contract_source(CONTRACT, &vm_ir_ops_contract())]
}

pub fn register(registry: &mut TestRegistry) {
    let cases: Vec<(&str, &str, &str, &str)> = vec![
        (
            "VMS.3.1",
            "div_up rounds up",
            "div_up is the ceiling of the quotient and agrees with mul_div on exact divisors",
            "div_rounding",
        ),
        (
            "VMS.3.2",
            "div_exact_op accepts exact division",
            "div_exact_op returns the quotient when the division has no remainder",
            "div_exact_op_accepts_only_exact",
        ),
        (
            "VMS.3.3",
            "mod helpers",
            "add_mod and mul_mod reduce correctly, including a u128-wide product",
            "mod_helpers",
        ),
        (
            "VMS.3.4",
            "wide mul_div",
            "mul_div / mul_div_up divide the 256-bit product without overflowing u128",
            "wide_mul_div",
        ),
        (
            "VMS.3.5",
            "mul_add and mul_sub",
            "mul_add adds and mul_sub subtracts after the wide product",
            "mul_add_sub",
        ),
        (
            "VMS.3.6",
            "clamp bounds",
            "clamp pins to either bound and passes values inside the range through",
            "clamp_bounds",
        ),
        (
            "VMS.3.7",
            "abs_diff and min/max",
            "abs_diff is symmetric same-width subtraction and max/min pick the wider value",
            "abs_diff_and_minmax",
        ),
        (
            "VMS.3.20",
            "abs_diff widens mixed operands",
            "binary operands are widened to the common type before abs_diff runs",
            "abs_diff_widens_operands",
        ),
        (
            "VMS.3.8",
            "stepped arithmetic",
            "increase / decrease step a value without mutating the source local",
            "stepped_arithmetic",
        ),
        (
            "VMS.3.9",
            "type ops",
            "type_id and type_is report the runtime type ids for every scalar and container kind",
            "type_ops",
        ),
        (
            "VMS.3.10",
            "cast_to targets",
            "cast_to converts between the integer widths, bools, bytes and containers",
            "cast_to_targets",
        ),
        (
            "VMS.3.11",
            "list container",
            "new_list / append / insert / take_first / take_last / remove / clear behave as a list",
            "list_container",
        ),
        (
            "VMS.3.12",
            "map container and merge",
            "new_map iterates keys in order and merge / clone keep the copies independent",
            "map_container_and_merge",
        ),
        (
            "VMS.3.13",
            "container key views",
            "keys / values return independent lists that can be consumed without touching the map",
            "container_views_are_lists",
        ),
        (
            "VMS.3.14",
            "byte size and choose",
            "byte / size read a byte string and choose selects on a condition",
            "byte_size_choose",
        ),
    ];

    for (id, name, description, function) in cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmIrOps");
        steps.extend(assert_returns_one(CONTRACT, function, description));
        register_success(registry, id, name, description, contract(), steps);
    }

    let revert_cases: Vec<(&str, &str, &str, &str, &str)> = vec![
        (
            "VMS.3.15",
            "div_exact_op rejects a remainder",
            "div_exact_op reverts when the division is not exact",
            "div_exact_op_rejects_remainder",
            "Arithmetic(521): arithmetic div_exact_op check failed with U8(10) and U8(3)",
        ),
        (
            "VMS.3.16",
            "mod helper rejects a zero modulus",
            "add_mod with a zero modulus reverts instead of dividing by zero",
            "mod_helper_rejects_zero_modulus",
            "Arithmetic(521): arithmetic add_mod check failed with U8(1), U8(2) and U8(0)",
        ),
        (
            "VMS.3.17",
            "mul_div rejects a zero divisor",
            "mul_div with a zero divisor reverts",
            "mul_div_rejects_zero_divisor",
            "Arithmetic(521): arithmetic mul_div check failed with U8(1), U8(1) and U8(0)",
        ),
        (
            "VMS.3.18",
            "mul_sub rejects underflow",
            "mul_sub reverts when the subtraction would go below zero",
            "mul_sub_rejects_underflow",
            "Arithmetic(521): arithmetic mul_sub check failed with U8(1), U8(1) and U8(5)",
        ),
        (
            "VMS.3.19",
            "clamp rejects inverted bounds",
            "clamp with lo above hi reverts",
            "clamp_rejects_inverted_bounds",
            "Arithmetic(521): arithmetic clamp check failed with U8(2), U8(3) and U8(1)",
        ),
        (
            "VMS.3.26",
            "merge rejects a duplicate key",
            "merge refuses a key that already exists in the destination",
            "merge_rejects_duplicate_key",
            "CompoPackError(515): duplicate key in merge",
        ),
        (
            "VMS.3.21",
            "increase rejects overflow",
            "increase past the width's maximum reverts",
            "increase_rejects_overflow",
            "Arithmetic(521): checked_add failed for 250 and 10",
        ),
        (
            "VMS.3.22",
            "decrease rejects underflow",
            "decrease below zero reverts",
            "decrease_rejects_underflow",
            "Arithmetic(521): checked_sub failed for 1 and 2",
        ),
        (
            "VMS.3.23",
            "cast_to rejects narrowing",
            "cast_to to u8 reverts when the value does not fit",
            "cast_to_rejects_narrowing",
            "CastFail(501): cannot cast U16(1000) to U8",
        ),
        (
            "VMS.3.24",
            "byte rejects an out-of-range index",
            "byte on an index past the end of the string reverts",
            "byte_rejects_out_of_range",
            "StackError(422): read buf byte overflow",
        ),
        (
            "VMS.3.25",
            "item_get rejects a missing key",
            "item_get on a map entry that does not exist reverts instead of returning nil",
            "item_get_rejects_missing_key",
            "CompoNoFindItem(516):",
        ),
    ];

    for (id, name, description, function, expected) in revert_cases {
        let mut steps = deploy_steps(CONTRACT, "Deploy VmIrOps");
        steps.push(sandbox_step(CONTRACT, function, description));
        register_revert(registry, id, name, description, contract(), steps, expected);
    }
}
