# motion-record

The recorder interface of the motion proof of concept: the `Recorder` trait that simulation and
training call every physics step, the `FileRecorder` that writes the episode record of P01, and the
`Tee` that feeds several recorders. It depends on `motion-formats` only, never on a viewer.
