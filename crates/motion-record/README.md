# motion-record

The recorder interface of the motion proof of concept: the `Recorder` trait that simulation and
training call every physics step, the `FileRecorder` that writes the episode record of P01, and the
`Tee` that feeds several recorders.

Every crate may depend on it. It depends on `motion-formats` only, never on a viewer; a test checks
that.

## Recording an episode

```rust,ignore
let mut recorder: Box<dyn Recorder> = Box::new(FileRecorder::create(path, &header)?);
for step in steps {
    recorder.step(&step)?;
}
recorder.finish(EndReason::Finished)?;
```

`create` makes missing folders and refuses a file that exists. After its first error a recorder is
dead: every later call returns `RecordError::Dead`. Without `finish` the file has no end record, and
readers report it as cut off. To write a file and show the episode at the same time, put both
recorders into a `Tee`.

`motion replay` (`crates/motion-cli`) shows a recorded episode.
