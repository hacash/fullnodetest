//! Exercise generated JSON documents against both parsers.

use super::{compare, handwritten_engine, serde_engine};
#[test]
fn differential_fuzz_agrees() {
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0
        }
        fn below(&mut self, n: u64) -> usize {
            (self.next() % n) as usize
        }
    }

    // Grammar-driven generator: produces well-formed docs, near-miss
    // malformed docs and token garbage.
    fn gen_doc(rng: &mut Lcg, depth: usize, sb: &mut String) {
        match rng.below(100) {
            // bare tokens (garbage mix)
            0..=24 => {
                sb.push(
                    [
                        '{', '}', '[', ']', '"', '\\', ':', ',', ' ', '\t', '\n', '0', '1', '9',
                        '-', '+', '.', 'e', 'E', 't', 'f', 'n', 'u', 'a', 'x',
                    ][rng.below(25)],
                );
            }
            // numbers
            25..=34 => {
                let mut num = String::new();
                if rng.below(2) == 0 {
                    num.push('-');
                }
                if rng.below(3) == 0 {
                    num.push('0');
                } else {
                    for _ in 0..1 + rng.below(3) {
                        num.push((b'1' + rng.below(9) as u8) as char);
                    }
                }
                if rng.below(2) == 0 {
                    num.push('.');
                    for _ in 0..1 + rng.below(2) {
                        num.push((b'0' + rng.below(10) as u8) as char);
                    }
                }
                if rng.below(2) == 0 {
                    num.push('e');
                    if rng.below(2) == 0 {
                        num.push(if rng.below(2) == 0 { '+' } else { '-' });
                    }
                    num.push((b'0' + rng.below(10) as u8) as char);
                }
                sb.push_str(&num);
            }
            // strings (valid escapes)
            35..=54 => {
                sb.push('"');
                let n = rng.below(4);
                for _ in 0..n {
                    match rng.below(6) {
                        0 => sb.push_str("\\\""),
                        1 => sb.push_str("\\\\"),
                        2 => sb.push_str("\\u4e2d"),
                        3 => sb.push_str("\\uD83D\\uDE00"),
                        4 => sb.push_str("\\n"),
                        _ => sb.push((b'a' + rng.below(26) as u8) as char),
                    }
                }
                sb.push('"');
            }
            55..=58 => sb.push_str(["true", "false", "null", "\"str\""][rng.below(4)]),
            // structured nesting
            59..=79 if depth < 4 => {
                if rng.below(2) == 0 {
                    sb.push('[');
                    let n = rng.below(4);
                    for i in 0..n {
                        if i > 0 {
                            sb.push(',');
                        }
                        gen_doc(rng, depth + 1, sb);
                    }
                    sb.push(']');
                } else {
                    sb.push('{');
                    let n = rng.below(3);
                    for i in 0..n {
                        if i > 0 {
                            sb.push(',');
                        }
                        sb.push('"');
                        sb.push((b'a' + rng.below(4) as u8) as char);
                        sb.push('"');
                        sb.push(':');
                        gen_doc(rng, depth + 1, sb);
                    }
                    sb.push('}');
                }
            }
            // near-miss malformed: trailing commas, empty items, escaped
            // keys, unquoted keys, missing colons, bad numbers, unclosed
            80..=88 => {
                let pick = rng.below(8);
                let base = match pick {
                    0 => "[1,2,",
                    1 => "{\"a\":1,,}",
                    2 => "{\"\\u0061\":1}",
                    3 => "{a:1}",
                    4 => "{\"a\" 1}",
                    5 => "{\"a\":01}",
                    6 => "[\"abc",
                    7 => "{\"a\":1 \"b\":2}",
                    _ => "{\"a\":}",
                };
                sb.push_str(base);
                if rng.below(2) == 0 {
                    sb.push('}');
                }
            }
            _ => {
                sb.push(match rng.below(3) {
                    0 => '{',
                    1 => '[',
                    _ => '"',
                });
            }
        };
    }

    let mut rng = Lcg(0x9E3779B97F4A7C15);
    for round in 0..3000 {
        let mut doc = String::new();
        gen_doc(&mut rng, 0, &mut doc);
        let label = format!("fuzz#{round}");
        compare(
            &label,
            &doc,
            super::super::strings::quoted_decoded(&doc),
            serde_engine::quoted_decoded(&doc),
        );
        compare(
            &label,
            &doc,
            handwritten_engine::split_array(&doc),
            serde_engine::split_array(&doc),
        );
        compare(
            &label,
            &doc,
            handwritten_engine::split_object(&doc),
            serde_engine::split_object(&doc),
        );
    }
}
