use std::sync::{Mutex, MutexGuard};

use super::census;
use super::harness::{self, Obs};

static G3_FIN_LOCK: Mutex<()> = Mutex::new(());

fn fin_lock() -> MutexGuard<'static, ()> {
    match G3_FIN_LOCK.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    }
}

enum Expect {
    U8(u8),
    U16(u16),
    U64(u64),
    Trap(u32),
    Any,
}

struct FinCase {
    tag: &'static str,
    case: &'static str,
    body: String,
    input: Vec<u8>,
    expect: Expect,

    extra: &'static [&'static str],
}

fn fin_case(c: &FinCase) -> Obs {
    let out = harness::assert3(&c.body, &c.input, None);
    match (&out, &c.expect) {
        (Obs::Ok(b), Expect::U8(v)) => assert_eq!(
            b,
            &v.to_be_bytes().to_vec(),
            "case {}: THREE-WAY CONSISTENT but pin drifted (fullnode comment suspect): {}",
            c.case,
            out.repr()
        ),
        (Obs::Ok(b), Expect::U16(v)) => assert_eq!(
            b,
            &v.to_be_bytes().to_vec(),
            "case {}: THREE-WAY CONSISTENT but pin drifted (fullnode comment suspect): {}",
            c.case,
            out.repr()
        ),
        (Obs::Ok(b), Expect::U64(v)) => assert_eq!(
            b,
            &v.to_be_bytes().to_vec(),
            "case {}: THREE-WAY CONSISTENT but pin drifted (fullnode comment suspect): {}",
            c.case,
            out.repr()
        ),
        (Obs::Trap(_), Expect::Trap(t)) => {
            let a = harness::fitsh_hvm_obs(&c.body, "run", &c.input);
            assert_eq!(
                a,
                Obs::Trap(*t),
                "case {}: THREE-WAY CONSISTENT but consensus trap pin drifted: {}",
                c.case,
                a.repr()
            );
        }
        _ => {}
    }
    census::record_case(c.tag, c.case);
    for t in c.extra {
        census::record_case(t, c.case);
    }
    out
}

fn run_all(cases: &[FinCase]) {
    let _serial = fin_lock();
    for c in cases {
        fin_case(c);
    }
}

const MAX_U128: &str = "340282366920938463463374607431768211455";
const BIG1: &str = "123456789012345678901234567890123456789";
const BIG2: &str = "98765432109876543210987654321";
const BIG3: &str = "555555555555555555555555555555555555";

fn fin2_cases() -> Vec<FinCase> {
    vec![
        FinCase {
            tag: "fin:FIN2:0:div_exact",
            case: "fin2.div_exact.exact",
            body: "return div_exact(8u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(4),
            extra: &["fin:round:Exact"],
        },
        FinCase {
            tag: "fin:FIN2:0:div_exact",
            case: "fin2.div_exact.inexact-trap90",
            body: "return div_exact(7u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::Trap(90),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN2:1:div_floor",
            case: "fin2.div_floor.basic",
            body: "return div_floor(7u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(3),
            extra: &["fin:round:Floor"],
        },
        FinCase {
            tag: "fin:FIN2:2:div_ceil",
            case: "fin2.div_ceil.basic",
            body: "return div_ceil(7u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(4),
            extra: &["fin:round:Ceil"],
        },
        FinCase {
            tag: "fin:FIN2:3:div_half_up",
            case: "fin2.div_half_up.tie",
            body: "return div_half_up(5u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(3),
            extra: &["fin:round:HalfUp"],
        },
        FinCase {
            tag: "fin:FIN2:4:div_half_even",
            case: "fin2.div_half_even.tie-even",
            body: "return div_half_even(5u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(2),
            extra: &["fin:round:HalfEven"],
        },
        FinCase {
            tag: "fin:FIN2:5:sqrt_mul_floor",
            case: "fin2.sqrt_mul_floor.basic",
            body: "return sqrt_mul_floor(3u64, 5u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(3),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN2:6:sqrt_mul_ceil",
            case: "fin2.sqrt_mul_ceil.basic",
            body: "return sqrt_mul_ceil(3u64, 5u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(4),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN2:7:quantize_floor",
            case: "fin2.quantize_floor.basic",
            body: "return quantize_floor(7u64, 5u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(5),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN2:8:quantize_ceil",
            case: "fin2.quantize_ceil.basic",
            body: "return quantize_ceil(7u64, 5u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(10),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN2:9:sat_add",
            case: "fin2.sat_add.u8-saturate",
            body: "return sat_add(200u8, 100u8) as bytes".into(),
            input: vec![],
            expect: Expect::U8(255),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN2:10:sat_sub",
            case: "fin2.sat_sub.u8-saturate",
            body: "return sat_sub(100u8, 200u8) as bytes".into(),
            input: vec![],
            expect: Expect::U8(0),
            extra: &[],
        },
        FinCase {
            tag: "fin:width-u128",
            case: "fin2.div_floor.u128-wide",
            body: format!("return div_floor({MAX_U128}u128, {BIG2}u128) as bytes"),
            input: vec![],
            expect: Expect::Any,
            extra: &[],
        },
        FinCase {
            tag: "fin:z-zero-90",
            case: "fin2.div.divisor-zero-90",
            body: "return div_floor(7u64, 0u64) as bytes".into(),
            input: vec![],
            expect: Expect::Trap(90),
            extra: &[],
        },
    ]
}

fn fin3_cases() -> Vec<FinCase> {
    vec![
        FinCase {
            tag: "fin:FIN3:0:mul_div_exact",
            case: "fin3.mul_div_exact.exact",
            body: "return mul_div_exact(10u64, 4u64, 5u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(8),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:0:mul_div_exact",
            case: "fin3.mul_div_exact.inexact-trap90",
            body: "return mul_div_exact(10u64, 4u64, 3u64) as bytes".into(),
            input: vec![],
            expect: Expect::Trap(90),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:1:mul_div_floor",
            case: "fin3.mul_div_floor.basic",
            body: "return mul_div_floor(10u64, 4u64, 3u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(13),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:2:mul_div_ceil",
            case: "fin3.mul_div_ceil.basic",
            body: "return mul_div_ceil(10u64, 4u64, 3u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(14),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:3:mul_div_half_up",
            case: "fin3.mul_div_half_up.half",
            body: "return mul_div_half_up(41u64, 1u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(21),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:4:mul_div_half_even",
            case: "fin3.mul_div_half_even.tie-even",
            body: "return mul_div_half_even(41u64, 1u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(20),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:5:dev_scaled_floor",
            case: "fin3.dev_scaled_floor.basic",
            body: "return dev_scaled_floor(110u64, 100u64, 1000u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(100),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:6:dev_scaled_ceil",
            case: "fin3.dev_scaled_ceil.basic",
            body: "return dev_scaled_ceil(111u64, 100u64, 1000u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(110),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:7:dev_scaled_half_even",
            case: "fin3.dev_scaled_half_even.basic",
            body: "return dev_scaled_half_even(105u64, 100u64, 1000u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(50),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:8:scaled_div_floor",
            case: "fin3.scaled_div_floor.basic",
            body: "return scaled_div_floor(10u64, 4u64, 3u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(13),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:9:scaled_div_ceil",
            case: "fin3.scaled_div_ceil.basic",
            body: "return scaled_div_ceil(10u64, 4u64, 3u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(14),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:10:scaled_div_half_up",
            case: "fin3.scaled_div_half_up.half",
            body: "return scaled_div_half_up(41u64, 1u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(21),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:11:scaled_div_half_even",
            case: "fin3.scaled_div_half_even.tie-even",
            body: "return scaled_div_half_even(41u64, 1u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(20),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:12:mul_shr_floor",
            case: "fin3.mul_shr_floor.basic",
            body: "return mul_shr_floor(10u64, 4u64, 3u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(5),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:13:mul_shr_ceil",
            case: "fin3.mul_shr_ceil.dropped-bit",
            body: "return mul_shr_ceil(41u64, 1u64, 1u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(21),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:14:scaled_add_floor",
            case: "fin3.scaled_add_floor.basic",

            body: "return scaled_add_floor(100u64, 3u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(250),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:15:scaled_add_ceil",
            case: "fin3.scaled_add_ceil.basic",
            body: "return scaled_add_ceil(100u64, 3u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(250),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:16:scaled_sub_floor",
            case: "fin3.scaled_sub_floor.basic",

            body: "return scaled_sub_floor(100u64, 1u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(50),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:17:scaled_sub_ceil",
            case: "fin3.scaled_sub_ceil.basic",
            body: "return scaled_sub_ceil(100u64, 1u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(50),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:18:mul_div_den_add_floor",
            case: "fin3.mul_div_den_add_floor.basic",
            body: "return mul_div_den_add_floor(100u64, 7u64, 3u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(70),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:19:mul_div_den_add_ceil",
            case: "fin3.mul_div_den_add_ceil.basic",
            body: "return mul_div_den_add_ceil(100u64, 7u64, 3u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(70),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:20:mul_div_den_sub_floor",
            case: "fin3.mul_div_den_sub_floor.basic",
            body: "return mul_div_den_sub_floor(100u64, 3u64, 13u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(30),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:21:mul_div_den_sub_ceil",
            case: "fin3.mul_div_den_sub_ceil.basic",
            body: "return mul_div_den_sub_ceil(100u64, 3u64, 13u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(30),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN3:22:u64_mad",
            case: "fin3.u64_mad.basic",
            body: "return u64_mad(100u64, 3u64, 10u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(130),
            extra: &[],
        },

        FinCase {
            tag: "fin:u64-mad-base-width",
            case: "fin3.u64_mad.base-u8-overflow-90",
            body: "return u64_mad(250u8, 3u64, 10u64) as bytes".into(),
            input: vec![],
            expect: Expect::Trap(90),
            extra: &[],
        },
        FinCase {
            tag: "fin:u64-mad-base-width",
            case: "fin3.u64_mad.base-u16-fits",
            body: "return u64_mad(5u16, 3u64, 10u64) as bytes".into(),
            input: vec![],
            expect: Expect::U16(35),
            extra: &[],
        },

        FinCase {
            tag: "fin:width-u128",
            case: "fin3.mul_div_floor.u128-wide",
            body: format!("return mul_div_floor({BIG1}u128, {BIG2}u128, {BIG3}u128) as bytes"),
            input: vec![],
            expect: Expect::Any,
            extra: &[],
        },

        FinCase {
            tag: "fin:data-dependent",
            case: "fin3.mul_div_half_up.from-data",
            body: "var a = (byte(data, 0) as u64)\nvar b = (byte(data, 1) as u64)\nvar r = mul_div_half_up(a, b, 7u64)\nreturn (r as u64) as bytes".into(),
            input: vec![200, 100],
            expect: Expect::Any,
            extra: &[],
        },
    ]
}

fn fin4_cases() -> Vec<FinCase> {
    vec![
        FinCase {
            tag: "fin:FIN4:0:mul_add_div_exact",
            case: "fin4.mul_add_div_exact.exact",
            body: "return mul_add_div_exact(10u64, 4u64, 5u64, 9u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(5),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:1:mul_add_div_floor",
            case: "fin4.mul_add_div_floor.basic",
            body: "return mul_add_div_floor(10u64, 4u64, 5u64, 9u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(5),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:2:mul_add_div_ceil",
            case: "fin4.mul_add_div_ceil.basic",
            body: "return mul_add_div_ceil(10u64, 4u64, 5u64, 9u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(5),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:3:mul_add_div_half_up",
            case: "fin4.mul_add_div_half_up.half",
            body: "return mul_add_div_half_up(10u64, 4u64, 4u64, 8u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(6),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:4:mul_add_div_half_even",
            case: "fin4.mul_add_div_half_even.half",
            body: "return mul_add_div_half_even(10u64, 4u64, 4u64, 8u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(6),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:5:mul_sub_div_exact",
            case: "fin4.mul_sub_div_exact.exact",
            body: "return mul_sub_div_exact(10u64, 4u64, 0u64, 8u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(5),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:6:mul_sub_div_floor",
            case: "fin4.mul_sub_div_floor.basic",
            body: "return mul_sub_div_floor(10u64, 4u64, 5u64, 9u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(3),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:7:mul_sub_div_ceil",
            case: "fin4.mul_sub_div_ceil.basic",
            body: "return mul_sub_div_ceil(10u64, 4u64, 5u64, 9u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(4),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:8:mul_sub_div_half_up",
            case: "fin4.mul_sub_div_half_up.half",
            body: "return mul_sub_div_half_up(10u64, 4u64, 0u64, 16u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(3),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:9:mul_sub_div_half_even",
            case: "fin4.mul_sub_div_half_even.tie-even",
            body: "return mul_sub_div_half_even(10u64, 4u64, 0u64, 16u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(2),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:10:mul3_div_exact",
            case: "fin4.mul3_div_exact.exact",
            body: "return mul3_div_exact(2u64, 3u64, 5u64, 3u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(10),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:11:mul3_div_floor",
            case: "fin4.mul3_div_floor.basic",
            body: "return mul3_div_floor(2u64, 3u64, 5u64, 7u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(4),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:12:mul3_div_ceil",
            case: "fin4.mul3_div_ceil.basic",
            body: "return mul3_div_ceil(2u64, 3u64, 5u64, 7u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(5),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:13:mul3_div_half_up",
            case: "fin4.mul3_div_half_up.half",
            body: "return mul3_div_half_up(2u64, 3u64, 5u64, 4u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(8),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:14:mul3_div_half_even",
            case: "fin4.mul3_div_half_even.tie-even",
            body: "return mul3_div_half_even(2u64, 3u64, 5u64, 4u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(8),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:15:wavg2_exact",
            case: "fin4.wavg2_exact.basic",
            body: "return wavg2_exact(10u64, 1u64, 30u64, 1u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(20),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:16:wavg2_floor",
            case: "fin4.wavg2_floor.half",
            body: "return wavg2_floor(10u64, 1u64, 31u64, 1u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(20),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:17:wavg2_ceil",
            case: "fin4.wavg2_ceil.half",
            body: "return wavg2_ceil(10u64, 1u64, 31u64, 1u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(21),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:18:wavg2_half_up",
            case: "fin4.wavg2_half_up.tie",
            body: "return wavg2_half_up(10u64, 1u64, 31u64, 1u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(21),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:19:wavg2_half_even",
            case: "fin4.wavg2_half_even.tie-even",
            body: "return wavg2_half_even(10u64, 1u64, 31u64, 1u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(20),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:20:lerp_exact",
            case: "fin4.lerp_exact.basic",
            body: "return lerp_exact(10u64, 30u64, 1u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(20),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:21:lerp_floor",
            case: "fin4.lerp_floor.half",
            body: "return lerp_floor(10u64, 31u64, 1u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(20),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:22:lerp_ceil",
            case: "fin4.lerp_ceil.half",
            body: "return lerp_ceil(10u64, 31u64, 1u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(21),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:23:lerp_half_up",
            case: "fin4.lerp_half_up.tie",
            body: "return lerp_half_up(10u64, 31u64, 1u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(21),
            extra: &[],
        },
        FinCase {
            tag: "fin:FIN4:24:lerp_half_even",
            case: "fin4.lerp_half_even.tie-even",
            body: "return lerp_half_even(10u64, 31u64, 1u64, 2u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(20),
            extra: &[],
        },
        FinCase {
            tag: "fin:z-zero-90",
            case: "fin4.mul_sub_div.negative-90",
            body: "return mul_sub_div_floor(5u64, 4u64, 100u64, 9u64) as bytes".into(),
            input: vec![],
            expect: Expect::Trap(90),
            extra: &[],
        },
    ]
}

fn finp_cases() -> Vec<FinCase> {
    vec![
        FinCase {
            tag: "fin:FINP3:0:abs_diff_lte",
            case: "finp3.abs_diff_lte.true",
            body: "return (abs_diff_lte(5u64, 9u64, 4u64) as u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(1),
            extra: &[],
        },
        FinCase {
            tag: "fin:FINP3:0:abs_diff_lte",
            case: "finp3.abs_diff_lte.false",
            body: "return (abs_diff_lte(5u64, 9u64, 3u64) as u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(0),
            extra: &[],
        },
        FinCase {
            tag: "fin:FINP4:0:within_bps",
            case: "finp4.within_bps.inside",
            body: "return (within_bps(105u64, 100u64, 10u64, 1000u64) as u64) as bytes".into(),
            input: vec![],
            expect: Expect::Any,
            extra: &[],
        },
        FinCase {
            tag: "fin:FINP4:0:within_bps",
            case: "finp4.within_bps.outside",
            body: "return (within_bps(120u64, 100u64, 10u64, 1000u64) as u64) as bytes".into(),
            input: vec![],
            expect: Expect::Any,
            extra: &[],
        },
        FinCase {
            tag: "fin:FINP4:1:cross_lte",
            case: "finp4.cross_lte.boundary-true",
            body: "return (cross_lte(2u64, 3u64, 3u64, 2u64) as u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(1),
            extra: &[],
        },
        FinCase {
            tag: "fin:FINP4:2:cross_gte",
            case: "finp4.cross_gte.true",
            body: "return (cross_gte(2u64, 4u64, 3u64, 2u64) as u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(1),
            extra: &[],
        },
        FinCase {
            tag: "fin:FINP4:3:cross_eq",
            case: "finp4.cross_eq.boundary-true",
            body: "return (cross_eq(2u64, 3u64, 3u64, 2u64) as u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(1),
            extra: &[],
        },
        FinCase {
            tag: "fin:FINP4:0:within_bps",
            case: "finp4.within_bps.tolerance-gt-scale",
            body: "return (within_bps(105u64, 100u64, 1001u64, 1000u64) as u64) as bytes".into(),
            input: vec![],
            expect: Expect::Any,
            extra: &[],
        },
    ]
}

fn finpow3_cases() -> Vec<FinCase> {
    vec![
        FinCase {
            tag: "fin:FINPOW3:0:rpow_half_up",
            case: "finpow3.rpow.scaled-square",
            body: "return rpow_half_up(3u64, 2u64, 10u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(1),
            extra: &[],
        },
        FinCase {
            tag: "fin:FINPOW3:0:rpow_half_up",
            case: "finpow3.rpow.half-up-per-mul",
            body: "return rpow_half_up(105u64, 2u64, 100u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(110),
            extra: &[],
        },
        FinCase {
            tag: "fin:z-zero-90",
            case: "finpow3.rpow.scale-zero-90",
            body: "return rpow_half_up(5u64, 3u64, 0u64) as bytes".into(),
            input: vec![],
            expect: Expect::Trap(90),
            extra: &[],
        },
        FinCase {
            tag: "fin:FINPOW3:0:rpow_half_up",
            case: "finpow3.rpow.zero-base",
            body: "return rpow_half_up(0u64, 5u64, 10u64) as bytes".into(),
            input: vec![],
            expect: Expect::U64(0),
            extra: &[],
        },
    ]
}

#[test]
fn g3_fin2_catalog() {
    run_all(&fin2_cases());
}

#[test]
fn g3_fin3_catalog() {
    run_all(&fin3_cases());
}

#[test]
fn g3_fin4_catalog() {
    run_all(&fin4_cases());
}

#[test]
fn g3_finp3_finp4_catalog() {
    run_all(&finp_cases());
}

#[test]
fn g3_finpow3_catalog() {
    run_all(&finpow3_cases());
}

#[test]
fn g3_fin_unknown_id_trap25_unreachable() {
    census::mark_unreachable(
        "fin:unknown-id-25",
        "fitsh frontend resolves FIN calls BY NAME via fin_source_call_spec (lang/syntax/call.rs parse_fin_func_spec); an unknown name is a compile-time fe:unknown-function rejection shared by both A and B channels, and the rv64 lowering only emits (family,id) pairs from the same FIN_SPECS table, so no fitsh body can reach the runtime fin_spec_lookup InstParamsErr(365) site. Hand-carried bytecode (the only route to an unknown id) is rejected on the rv64 channel as rx:bytecode-splice.",
    );
}
