//! Resource generations are identities, not just per-game generation counters.
use std::sync::Arc;

/// The same numeric generation in two games can describe different reloads. Require the
/// shared published render store and both resource-source generations as well.
pub(in crate::game) fn same<R, S: PartialEq>(
    first_render: &Arc<R>,
    first_source: &S,
    first_data: &S,
    second_render: &Arc<R>,
    second_source: &S,
    second_data: &S,
) -> bool {
    Arc::ptr_eq(first_render, second_render)
        && first_source == second_source
        && first_data == second_data
}
