//! Differential tests inspect the entire machine state, which the production
//! lockstep API deliberately keeps private. Build the same backend source here,
//! and keep each native image bound to its own verified module and container.
use container::CalcContainer;
use rv64::*;
use verify::CalcModule;

#[path = "../../../hvm/rv64/src/aot.rs"]
mod backend;
pub use backend::AotOutcome;

pub struct Probe {
    image: backend::AotFunc,
    module: CalcModule,
    container: CalcContainer,
}
pub type State = (AotOutcome, [u64; 32], Vec<u8>);

impl Probe {
    pub fn new(container: &CalcContainer, cap: &SpaceCap) -> Option<Self> {
        let module = verify::verify_container_with_cap(container, cap).ok()?;
        let image = backend::aot_compile(&module, container)?;
        Some(Self {
            image,
            module,
            container: container.clone(),
        })
    }
    pub fn run_with_state(&self, input: &[u8], budget: u64) -> State {
        self.image
            .run_with_state(&self.module, &self.container, input, budget)
    }
}

pub fn run_with_state(
    container: &CalcContainer,
    cap: &SpaceCap,
    input: &[u8],
    budget: u64,
) -> Option<State> {
    Some(Probe::new(container, cap)?.run_with_state(input, budget))
}
