# motion-env

The environments that training steps, and the batch that steps many of them in parallel on the CPU.
No Python in this crate: `motion-bridge` wraps it. The batch (`Batch`) steps N environments with seeds, restarts and failure handling.
The pool is the batch's own: `threads()` is the size the pool reports, the number a bench records.

Every number an environment writes is finite, also in the step that ends the episode and after
`reset`; a simulation state that is not finite ends the episode as `Terminated`. Every task's tests
call `conformance::check`.
