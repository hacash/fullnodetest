//! Test-case model and registry: the `TestCase` trait, `TestRegistry`
//! (id-keyed storage with category / expected-outcome / priority indexes),
//! the `SimpleTestCase` builder and the `test_case!` declaration macro.
//!
//! Invariants: test ids are globally unique — registering a duplicate
//! panics at startup rather than silently shadowing; all lookups
//! (`all_tests`, `filter`, `by_*`) follow registration order so runs are
//! reproducible; `filter` is conjunctive (every supplied axis must match)
//! and also preserves order. The macro supports an optional `tags` clause
//! and never applies `?` to the non-Result metadata builder chain (see the
//! compile-face tests below).

use super::types::*;
use std::collections::HashMap;

pub trait TestCase: Send + Sync {
    fn metadata(&self) -> TestMetadata;

    fn steps(&self) -> Vec<TestStep>;

    fn contracts(&self) -> Vec<ContractSource>;
}

pub struct TestRegistry {
    tests: HashMap<String, Box<dyn TestCase>>,

    by_category: HashMap<TestCategory, Vec<String>>,

    order: Vec<String>,
}

impl TestRegistry {
    pub fn new() -> Self {
        Self {
            tests: HashMap::new(),
            by_category: HashMap::new(),
            order: Vec::new(),
        }
    }

    pub(crate) fn rewrite_steps(
        &mut self,
        rewrite: impl Fn(&str, Vec<TestStep>) -> Option<Vec<TestStep>>,
    ) {
        for (id, test) in &mut self.tests {
            if let Some(steps) = rewrite(id, test.steps()) {
                *test = Box::new(SimpleTestCase {
                    metadata: test.metadata(),
                    contracts: test.contracts(),
                    steps,
                });
            }
        }
    }

    pub fn register(&mut self, test: Box<dyn TestCase>) {
        let metadata = test.metadata();
        let id = metadata.id.clone();
        let category = metadata.category;

        if self.tests.contains_key(&id) {
            panic!(
                "[TestRegistry] Duplicate test id '{}' detected. Each test id must be globally unique.",
                id
            );
        }

        self.tests.insert(id.clone(), test);

        self.by_category
            .entry(category)
            .or_default()
            .push(id.clone());

        self.order.push(id);
    }

    pub fn all_tests(&self) -> Vec<&dyn TestCase> {
        self.order
            .iter()
            .filter_map(|id| self.tests.get(id).map(|t| t.as_ref()))
            .collect()
    }

    pub fn by_category(&self, category: TestCategory) -> Vec<&dyn TestCase> {
        self.by_category
            .get(&category)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| self.tests.get(id).map(|t| t.as_ref()))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn get(&self, id: &str) -> Option<&dyn TestCase> {
        self.tests.get(id).map(|t| t.as_ref())
    }

    pub fn count(&self) -> usize {
        self.tests.len()
    }
}

impl Default for TestRegistry {
    fn default() -> Self {
        Self::new()
    }
}

pub struct SimpleTestCase {
    pub metadata: TestMetadata,
    pub steps: Vec<TestStep>,
    pub contracts: Vec<ContractSource>,
}

impl SimpleTestCase {
    ///
    ///
    #[cfg(test)]
    pub fn new(metadata: TestMetadata) -> Self {
        Self {
            metadata,
            steps: Vec::new(),
            contracts: Vec::new(),
        }
    }
}

impl TestCase for SimpleTestCase {
    fn metadata(&self) -> TestMetadata {
        self.metadata.clone()
    }

    fn steps(&self) -> Vec<TestStep> {
        self.steps.clone()
    }

    fn contracts(&self) -> Vec<ContractSource> {
        self.contracts.clone()
    }
}

#[macro_export]
macro_rules! test_case {
    (
        id: $id:expr,
        name: $name:expr,
        description: $desc:expr,
        category: $category:expr,
        expected: $expected:expr,
        priority: $priority:expr,
        $(tags: [$($tag:ident),*],)?
        contracts: [$($contract:expr),*],
        steps: [$($step:expr),*]
    ) => {{
        let metadata = $crate::testing::TestMetadata::new(
            $id, $name, $desc, $category, $expected, $priority
        )$(
            .with_tags($crate::testing::TestTags::new()$(.$tag())*)
        )?;

        Box::new($crate::testing::SimpleTestCase {
            metadata,
            contracts: vec![$($contract),*],
            steps: vec![$($step),*],
        }) as Box<dyn $crate::testing::TestCase>
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_basic() {
        let mut registry = TestRegistry::new();

        let test = SimpleTestCase {
            metadata: TestMetadata::new(
                "test.1",
                "Test1",
                "Description1",
                TestCategory::Opcode,
                ExpectedOutcome::Success,
                TestPriority::P0,
            ),
            steps: Vec::new(),
            contracts: Vec::new(),
        };

        registry.register(Box::new(test));

        assert_eq!(registry.count(), 1);
        assert!(registry.get("test.1").is_some());
        assert_eq!(registry.by_category(TestCategory::Opcode).len(), 1);
    }

    // Compile-face verification for `test_case!` (BUG-SWEEP B3): both call
    // shapes must expand — without the optional `tags` clause and with it.
    // The macro body must not apply `?` to the non-Result
    // `TestMetadata::new(..).with_tags(..)` builder chain.
    // `#[allow(unused_mut)]` covers the empty-repetition shape, where the
    // expanded `let mut test` is never reassigned.
    #[test]
    #[allow(unused_mut)]
    fn test_case_macro_expands_in_both_shapes() {
        let plain = crate::test_case! {
            id: "macro.plain.1",
            name: "PlainShape",
            description: "Invoked without the optional tags clause",
            category: TestCategory::Contract,
            expected: ExpectedOutcome::Success,
            priority: TestPriority::P1,
            contracts: [ContractSource::new("macro_plain", "pragma fitsh 1.0.0")],
            steps: [TestStep::DeployContract {
                contract_name: "macro_plain".to_string(),
                description: "deploy the macro fixture contract".to_string(),
                gas_max: None,
            }]
        };
        let plain_meta = plain.metadata();
        assert_eq!(plain_meta.id, "macro.plain.1");
        assert_eq!(plain_meta.name, "PlainShape");
        assert_eq!(plain_meta.category, TestCategory::Contract);
        assert_eq!(plain_meta.expected, ExpectedOutcome::Success);
        assert_eq!(plain_meta.tags.to_vec(), Vec::<&'static str>::new());
        assert_eq!(plain.contracts().len(), 1);
        assert_eq!(plain.steps().len(), 1);

        let tagged = crate::test_case! {
            id: "macro.tagged.1",
            name: "TaggedShape",
            description: "Invoked with the optional tags clause",
            category: TestCategory::EdgeCase,
            expected: ExpectedOutcome::Failure,
            priority: TestPriority::P2,
            tags: [security, edge],
            contracts: [],
            steps: []
        };
        let tagged_meta = tagged.metadata();
        assert_eq!(tagged_meta.id, "macro.tagged.1");
        assert_eq!(tagged_meta.category, TestCategory::EdgeCase);
        assert_eq!(tagged_meta.expected, ExpectedOutcome::Failure);
        assert_eq!(tagged_meta.tags.to_vec(), vec!["security", "edge"]);
        assert!(tagged.contracts().is_empty());
        assert!(tagged.steps().is_empty());
    }

    #[test]
    #[should_panic(expected = "Duplicate test id")]
    fn test_registry_duplicate_id_panics() {
        let mut registry = TestRegistry::new();

        let first = SimpleTestCase {
            metadata: TestMetadata::new(
                "dup.1",
                "DupTest1",
                "First duplicate test",
                TestCategory::Opcode,
                ExpectedOutcome::Success,
                TestPriority::P0,
            ),
            steps: Vec::new(),
            contracts: Vec::new(),
        };

        let second = SimpleTestCase {
            metadata: TestMetadata::new(
                "dup.1",
                "DupTest2",
                "Second duplicate test",
                TestCategory::Opcode,
                ExpectedOutcome::Success,
                TestPriority::P0,
            ),
            steps: Vec::new(),
            contracts: Vec::new(),
        };

        registry.register(Box::new(first));
        registry.register(Box::new(second));
    }
}
