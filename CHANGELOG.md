# Changelog

## 0.2.0

### Fixed
- A job that got only some of its resources kept them. Allocation is now all or nothing.
- A requirement naming an unknown pool was granted. Such a job is now moved to `rejected`, as is one larger than its pool.
- A waiting job went to the back of the queue, not the front as documented.
- `select_worker` returned an arbitrary underloaded worker. It now returns the least loaded one.
- `complete` on a job that never started released other jobs' resources.
- A job at exactly its deadline was neither at risk nor overdue. It is now at risk.
- The same priority inversion could be listed twice.
- Very large time steps no longer overflow.

### Added
- `Default` for the types with `new`.
