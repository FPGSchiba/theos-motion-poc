# motion-env

The environments that training steps, and the batch that steps many of them in parallel on the CPU.
No Python in this crate: `motion-bridge` wraps it. The batch (`Batch`) steps N environments with seeds, restarts and failure handling.
