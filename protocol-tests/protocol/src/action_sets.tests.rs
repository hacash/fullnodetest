/// ```
/// use protocol::{action_sets::{Guards, Transfers}, compose_actions};
///
/// compose_actions! {
///     groups: [Transfers, Guards],
///     enum: SidechainAction,
///     exec_params: protocol::exec::exec_params,
///     bindings: SidechainBinding,
/// }
/// ```
#[allow(dead_code)]
struct DocExample0;

/// ```compile_fail,E0080
/// use protocol::{action_sets::Transfers, compose_actions};
///
/// #[action_derive::action(kind = 1, tx_min = 1, scope = TOP)]
/// pub struct LocalAction {
///     pub marker: field::Uint1,
/// }
///
/// compose_actions! {
///     groups: [Transfers],
///     enum: SidechainAction,
///     profile: sdk,
///     items: { action LocalAction },
/// }
/// ```
#[allow(dead_code)]
struct DocExample1;

/// ```compile_fail,E0080
/// use protocol::{action_sets::Transfers, compose_actions};
///
/// #[action_derive::action(kind = 0x0A01, tx_min = 1, scope = TOP)]
/// pub struct LocalAction {
///     pub marker: field::Uint1,
/// }
///
/// compose_actions! {
///     groups: [Transfers],
///     enum: SidechainAction,
///     profile: sdk,
///     items: { action LocalAction scope = CALL_ONLY },
/// }
/// ```
#[allow(dead_code)]
struct DocExample2;
