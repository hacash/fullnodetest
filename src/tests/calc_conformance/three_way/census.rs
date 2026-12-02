use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, OnceLock};

use super::coverage_matrix;

#[derive(Default)]
pub struct Census {
    hits: BTreeMap<String, BTreeSet<String>>,
    unreachable: BTreeMap<String, String>,
}

impl Census {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, tag: &str) {
        self.record_case(tag, "<unnamed>");
    }

    pub fn record_case(&mut self, tag: &str, case: &str) {
        self.hits
            .entry(tag.to_string())
            .or_default()
            .insert(case.to_string());
    }

    pub fn mark_unreachable(&mut self, tag: &str, reason: &str) {
        self.unreachable.insert(tag.to_string(), reason.to_string());
    }

    pub fn missing(&self) -> Vec<String> {
        let denom = coverage_matrix::coverage_tags();
        denom
            .into_iter()
            .filter(|t| {
                let ts = t.to_string();
                !self.hits.contains_key(&ts) && !self.unreachable.contains_key(&ts)
            })
            .map(String::from)
            .collect()
    }

    pub fn report(&self) -> String {
        let mut out = String::new();
        let denom = coverage_matrix::coverage_tags();
        let denom_len = denom.len();
        let hit_len = self.hits.len();
        let unreach_len = self.unreachable.len();
        out.push_str(&format!(
            "census: denominator {denom_len} = hits {hit_len} + unreachable {unreach_len} + missing {}\n",
            self.missing().len()
        ));

        let unknown: Vec<&String> = self
            .hits
            .keys()
            .chain(self.unreachable.keys())
            .filter(|t| !denom.iter().any(|d| d == t))
            .collect();
        if !unknown.is_empty() {
            out.push_str(&format!(
                "census WARNING: tags not in the denominator (typo or stale): {unknown:?}\n"
            ));
        }
        out
    }

    pub fn assert_full_coverage(&self) {
        let missing = self.missing();
        let unknown: Vec<&String> = {
            let denom = coverage_matrix::coverage_tags();
            self.hits
                .keys()
                .chain(self.unreachable.keys())
                .filter(|t| !denom.iter().any(|d| d == t) && !t.starts_with("fin:"))
                .collect()
        };
        assert!(
            unknown.is_empty(),
            "census: tags outside the denominator: {unknown:?}"
        );
        assert!(
            missing.is_empty(),
            "census: coverage gap — {} of {} denominator items hit:\n{}",
            missing.len(),
            coverage_matrix::DENOMINATOR_LEN,
            self.report()
        );
    }
}

pub fn global() -> std::sync::MutexGuard<'static, Census> {
    static G: OnceLock<Mutex<Census>> = OnceLock::new();
    G.get_or_init(|| Mutex::new(Census::new()))
        .lock()
        // Census is pure bookkeeping: a sibling test panicking while holding
        // the guard (parallel cargo test) must not poison every later
        // recorder. Recover the intact map instead of cascading failures.
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn record_case(tag: &str, case: &str) {
    global().record_case(tag, case);
}

pub fn mark_unreachable(tag: &str, reason: &str) {
    global().mark_unreachable(tag, reason);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn census_bookkeeping_mechanism() {
        let mut c = Census::new();
        c.record_case("op:ADD:Im", "G1.add.basic");
        c.record_case("op:ADD:Im", "G1.add.edge");
        c.record("op:ADD:Imc");
        c.mark_unreachable("op:POP:Im", "bytecodegen artifact, never an IRNode");
        assert_eq!(c.hits["op:ADD:Im"].len(), 2);
        assert!(c.hits.contains_key("op:ADD:Imc"));

        assert_eq!(c.missing().len(), coverage_matrix::DENOMINATOR_LEN - 3);
        let rep = c.report();
        assert!(rep.contains("denominator"), "{rep}");
    }

    #[test]
    fn global_registry_grows_with_cases() {
        record_case("g:div-zero-90", "smoke.divzero");
        record_case("g:div-zero-90", "smoke.divzero");
        let g = global();
        assert_eq!(g.hits["g:div-zero-90"].len(), 1);
        // Assert only on a tag this test itself recorded: asserting on a tag
        // some *other* case records (or that depends on the census being
        // incomplete) races the parallel cargo-test scheduler.
        assert!(!g.missing().contains(&"g:div-zero-90".to_string()));
    }
}
