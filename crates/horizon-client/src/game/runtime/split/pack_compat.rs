//! Resource generations are identities, not just per-game generation counters.
use std::sync::Arc;

/// The same numeric generation in two games can describe different reloads. Require the
/// shared published render store and both resource-source generations as well.
pub(super) fn same<R, S: PartialEq>(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_counters_do_not_make_independently_reloaded_resources_identical() {
        let render = Arc::new(7_u64);
        let shared = render.clone();
        let independent = Arc::new(7_u64);
        assert!(same(&render, &1, &2, &shared, &1, &2));
        assert!(!same(&render, &1, &2, &independent, &1, &2));
        assert!(!same(&render, &1, &2, &shared, &3, &2));
        assert!(!same(&render, &1, &2, &shared, &1, &3));
    }
}
