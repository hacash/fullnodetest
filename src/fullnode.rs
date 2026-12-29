pub use minter::Simulation;

pub fn fullnode(cnfpath: &str) {
    Simulation::start(cnfpath).and_then(Simulation::wait).expect("run simulation node");
}
