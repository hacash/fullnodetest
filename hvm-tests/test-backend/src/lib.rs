//! A deliberately small, independent executor for the public replacement tests.
//! Unsupported local instructions are fixture errors, never a fallback to Builtin.
use hvm_exec::rt::{Bytecode, Bytecode::*, Value, VmrtErr, VmrtRes};
use hvm_exec::{is_host, Executor, LocalCost, Rules, Run, Stop, Work};
use std::sync::{
    atomic::{AtomicUsize, Ordering::Relaxed},
    Arc, Mutex,
};

#[derive(Default)]
struct Stats {
    prepared: AtomicUsize,
    resumes: Mutex<Vec<(usize, usize)>>,
    dropped: AtomicUsize,
    fallbacks: AtomicUsize,
}

#[derive(Default, Clone)]
pub struct TestBackend {
    stats: Arc<Stats>,
    fail_optimization: bool,
}

impl TestBackend {
    pub fn new(available: bool) -> Result<Self, &'static str> {
        if !available {
            return Err("test executor unavailable");
        }
        Ok(Self::default())
    }
    pub fn without_optimization(mut self) -> Self {
        self.fail_optimization = true;
        self
    }
    pub fn prepared(&self) -> usize {
        self.stats.prepared.load(Relaxed)
    }
    pub fn resumes(&self) -> usize {
        self.stats.resumes.lock().unwrap().len()
    }
    pub fn positions(&self) -> Vec<(usize, usize)> {
        self.stats.resumes.lock().unwrap().clone()
    }
    pub fn dropped(&self) -> usize {
        self.stats.dropped.load(Relaxed)
    }
    pub fn fallbacks(&self) -> usize {
        self.stats.fallbacks.load(Relaxed)
    }
}

pub struct Image {
    id: usize,
    stats: Arc<Stats>,
    // A one-instruction specialization. A failed optimization always uses
    // the same engine's direct loop for the entire frame.
    first: Option<Bytecode>,
}

impl Drop for Image {
    fn drop(&mut self) {
        self.stats.dropped.fetch_add(1, Relaxed);
    }
}

impl Executor for TestBackend {
    type Image = Image;
    fn prepare(&self, code: &[u8], _: &Rules<'_>) -> Image {
        let id = self.stats.prepared.fetch_add(1, Relaxed);
        let first = if self.fail_optimization {
            self.stats.fallbacks.fetch_add(1, Relaxed);
            None
        } else {
            code.first().and_then(|b| Bytecode::try_from_u8(*b).ok())
        };
        Image {
            id,
            stats: self.stats.clone(),
            first,
        }
    }

    fn resume(
        &self,
        image: &Image,
        work: &mut Work,
        run: &mut Run<'_, impl FnMut(LocalCost) -> VmrtErr>,
    ) -> VmrtRes<Stop> {
        self.stats.resumes.lock().unwrap().push((image.id, work.pc));
        let code = run.code();
        let rules = run.rules();
        loop {
            run.poll()?;
            let Some(&byte) = code.get(work.pc) else {
                return Ok(Stop::Return(Value::Nil));
            };
            let op = match (work.pc, image.first) {
                (0, Some(op)) => op,
                _ => Bytecode::try_from_u8(byte)?,
            };
            if is_host(op) {
                return Ok(Stop::Host);
            }
            let value = run.local(op, |cost, _| {
                work.pc += 1;
                match op {
                    PNIL => work.push(Value::Nil)?,
                    PTRUE | PFALSE => work.push(Value::Bool(op == PTRUE))?,
                    P0 | P1 | P2 | P3 => work.push(Value::U8(op as u8 - P0 as u8))?,
                    PU8 => {
                        let n = work.read_u8(code)?;
                        work.push(Value::U8(n))?;
                    }
                    PBUF | PBUFL => {
                        let n = if op == PBUF {
                            work.read_u8(code)? as usize
                        } else {
                            work.read_u16(code)? as usize
                        };
                        let v = work.read_buffer(code, n)?;
                        v.check_value_cap(rules.cap)?;
                        cost.resource(rules.prices.stack_copy(v.val_size()));
                        work.push(v)?;
                    }
                    ALLOC => {
                        let n = work.read_u8(code)?;
                        work.local_alloc(n)?;
                        cost.resource(rules.prices.one_local_alloc.saturating_mul(n as i64));
                    }
                    BRS => {
                        let offset = work.read_u8(code)? as i8;
                        if work.pop()?.extract_bool()? {
                            work.jump_relative(offset as isize)?;
                        }
                    }
                    ADD => {
                        let y = work.pop()?;
                        let x = work.peek()?;
                        let (lhs, rhs) = Value::arithmetic_args2(x, &y)?;
                        *x = hvm_exec::math::checked_binary(ADD, &lhs, &rhs)?;
                    }
                    POP => {
                        work.pop()?;
                    }
                    NOP => {}
                    RET => return Ok(Some(work.pop()?)),
                    END => return Ok(Some(Value::Nil)),
                    _ => panic!("opcode {op:?} outside the replacement fixture"),
                }
                Ok(None)
            })?;
            if let Some(v) = value {
                return Ok(Stop::Return(v));
            }
        }
    }
}
