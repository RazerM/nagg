/// Configures the global thread pool with a larger stack, because parsing and
/// formatting recurse on nested expressions.
pub(crate) fn initialize_thread_pool(script_count: usize) {
    const STACK_SIZE: usize = 64 * 1024 * 1024;

    let mut builder = rayon::ThreadPoolBuilder::new().stack_size(STACK_SIZE);
    if script_count <= 1 {
        builder = builder.num_threads(1);
    }
    let _ = builder.build_global();
}
