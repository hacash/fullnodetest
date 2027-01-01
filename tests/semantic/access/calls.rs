//! Call route, effect, provider, state and continuation form. Modelled
//! sites outside deployment reach keep their earlier refusal in the trace.
use super::*;
const SITES: &str = include_str!("../../../semantics/hvm/sites.tsv");
fn token(s: &str, linked: bool) -> usize {
    match s {
        "A" => A,
        "U" => U,
        "L" => L,
        "U[i]" | "A[i]" | "W[i]" | "T[i]" => L,
        "L[i]" => {
            if linked {
                U
            } else {
                D
            }
        }
        _ => panic!("unknown call anchor {s}"),
    }
}
fn origin(route: &[&str], target: &str) -> Option<usize> {
    let key = match target {
        "This" => route[4],
        "Self" | "Super" | "Upper" => route[6],
        _ => "-",
    };
    (key != "-").then(|| token(key, false))
}
fn marker(i: usize) -> u8 {
    11 + 7 * i as u8
}
fn view(site: &str, linked: bool, t: &str) -> bool {
    linked && matches!(site, "M7" | "M8" | "A2" | "A5") && matches!(t, "Ext" | "Use" | "CODE_CALL")
}
fn make_probe(site: &str, t: &str, e: &str, expected: Option<usize>) -> Vec<u8> {
    let mut probe = vec![];
    if site == "A6" {
        probe.extend(op![PU8, 113, PU8, 41 + A, SPUT])
    }
    probe.extend(invoke(t, e, u8::from(site == "M0") * 2, LOOKUP));
    if t != "CODE_CALL" {
        probe.extend(op![PU8, marker(expected.unwrap_or(D)), EQ, AST, P0, RET])
    }
    probe
}
fn provider(index: usize, check_context: bool, first: Option<usize>, splice: bool) -> Vec<u8> {
    let mut code = vec![];
    if check_context {
        code.extend(op![NTENV, 1, POP]);
        if let Some(owner) = first {
            code.extend(op![PU8, 113, SGET, PU8, 41 + owner, EQ, AST]);
        }
    }
    code.extend(op![PU8, marker(index)]);
    if splice {
        code.extend(op![POP, P0])
    }
    code.push(RET as u8);
    code
}
fn one(b: &Book, r: &[&str]) {
    let (site, target, requested, permission) = (r[1], r[2], r[3], r[4]);
    let route = table(SITES).find(|s| s[0] == site).unwrap();
    let depth = route[2].parse::<usize>().unwrap();
    let linked = matches!(site, "M2" | "M7" | "M8" | "A1" | "A2" | "A5" | "A7");
    let splice = target == "CODE_CALL";
    let resolves = permission == "RESOLVE";
    let super_call = target == "Super";
    let source = origin(&route, target);
    let no_parent = super_call && linked && matches!(source, Some(L | U));
    let circular = view(site, linked, target);
    let expected = if resolves {
        let anchor = token(r[5], linked);
        if let Some(i) = source {
            assert_eq!(i, anchor)
        }
        assert_eq!(r[7] == "yes", target == "Ext" && requested == "Edit");
        assert_eq!(r[8].parse::<usize>().unwrap(), depth + 1);
        assert_eq!(r[9], if splice { route[3] } else { requested });
        assert_eq!((r[12], r[13]), ("O", "O"));
        match r[6] {
            "direct parents in order" if no_parent => None,
            "direct parents in order" => Some(if anchor == A { U } else { D }),
            "anchor only" | "anchor then direct parents in order" => Some(anchor),
            _ => unreachable!(),
        }
    } else {
        None
    };
    let reads = resolves && r[9] != "Pure";
    let owner = (reads && r[10] != "-").then(|| token(r[10], linked));
    let probe = make_probe(site, target, requested, expected);
    let mut images = Images::new(site, probe.clone());
    images.init_keys = owner.is_some();
    if circular {
        images.libraries[L] = vec![U];
        images.model = Some("does not exist")
    } else if matches!(target, "Ext" | "Use" | "CODE_CALL") && route[6] == "L" {
        images.libraries[L] = vec![D]
    }
    if super_call && source.is_some() {
        if no_parent {
            images.model = Some("call target function")
        } else if source == Some(A) {
            images.parents[A] = vec![U, L];
            images.libraries[A].clear()
        } else if source == Some(L) {
            images.parents[L] = vec![D]
        }
    }
    for i in 0..4 {
        images.funcs[i].push(fun(LOOKUP, provider(i, reads, owner, splice)))
    }
    let ctx = assemble(b, site, images, parent(b), false);
    let (out, trace) = ctx.execute(b);
    let op = if splice { CODE_CALL } else { CALL };
    let f = trace
        .frames
        .iter()
        .find(|f| f.code == probe)
        .expect("site reached");
    let call = f
        .sites
        .iter()
        .find(|s| f.code[s.pc] == op as u8)
        .expect("dispatch reached");
    let providers = trace
        .frames
        .iter()
        .filter_map(|f| {
            (0..4)
                .find(|&j| f.code == provider(j, reads, owner, splice))
                .map(|i| (i, f))
        })
        .collect::<Vec<_>>();
    note(format!(
        "site={site} target={target} effect={requested} gate={permission} actual providers={:?}",
        providers.iter().map(|item| item.0).collect::<Vec<_>>()
    ));
    let Some(want) = expected else {
        let why = if resolves { "CallNotExist" } else { permission };
        failure(out, why);
        assert!(providers.is_empty());
        assert!(call.resumed.is_none());
        return;
    };
    let ok = out.unwrap();
    assert_eq!(zbal(&ok.snapshot, b.cc), 0);
    assert_eq!(providers.len(), 1);
    let (found, callee) = providers[0];
    assert_eq!(found, want);
    if reads {
        let addr = match r[11] {
            "P" => b.aa,
            "S" => ctx.script.unwrap(),
            code => addr_of(b, token(code, linked)),
        };
        let read = callee
            .sites
            .iter()
            .find(|s| callee.code[s.pc] == NTENV as u8)
            .unwrap();
        assert_eq!(
            read.resumed.as_ref().unwrap().last(),
            Some(&Value::Address(addr))
        );
    }
    if splice {
        assert_eq!(callee.returned, Some(Value::U8(0)));
        assert!(call.resumed.is_none());
    } else {
        assert_eq!(callee.returned, Some(Value::U8(marker(want))));
        assert_eq!(
            call.resumed.as_ref().unwrap().last(),
            Some(&Value::U8(marker(want)))
        );
        assert_eq!(f.returned, Some(Value::U8(0)));
    }
}
#[test]
fn all_call_targets() {
    let b = Book::new();
    let mut n = 0;
    for r in table(include_str!("../../../semantics/hvm/calls.tsv")) {
        let model = (matches!(r[1], "M7" | "M8" | "A2" | "A5")
            && matches!(r[2], "Ext" | "Use" | "CODE_CALL"))
            || matches!(r[1], "M2" | "M7" | "M8" | "A1" | "A2" | "A5" | "A7") && r[2] == "Super";
        verify(r[0], if model { "MODEL" } else { "BLOCK" }, || one(&b, &r));
        n += 1;
    }
    assert_eq!(n, 418);
    finish()
}
