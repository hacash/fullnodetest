/// ```compile_fail,E0061
/// use base::{ActionConf, types::{TxBuilder, TxSign}};
/// fn seal<A: ActionConf, T: TxSign>(builder: TxBuilder<A,T>) {
///     builder.finalize();
/// }
/// ```
#[allow(dead_code)]
struct DocExample0;

/// ```compile_fail,E0277
/// use base::{ActionConf, types::{Transaction, TxRef, TxSign}};
/// fn seal<A: ActionConf, T: TxSign>(tx: Transaction<A,T>) -> TxRef<A,T> {
///     tx.into()
/// }
/// ```
#[allow(dead_code)]
struct DocExample1;
