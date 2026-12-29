/// ```compile_fail,E0061
/// use base::{ActionConf, BlockHashFn, types::{BlockBuilder, TxSign}};
/// fn seal<A: ActionConf, T: TxSign>(b: BlockBuilder<A, T>, hash: BlockHashFn) {
///     b.finalize(hash);
/// }
/// ```
#[allow(dead_code)]
struct DocExample0;
