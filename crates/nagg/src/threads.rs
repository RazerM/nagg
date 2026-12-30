/// Configures the global thread pool with a larger stack, because parsing and
/// formatting recurse on nested expressions.
pub(crate) fn initialize_thread_pool() {
    const STACK_SIZE: usize = 64 * 1024 * 1024;

    // This only fails if the pool already exists, which is fine as well.
    let _ = rayon::ThreadPoolBuilder::new()
        .stack_size(STACK_SIZE)
        .build_global();
}
