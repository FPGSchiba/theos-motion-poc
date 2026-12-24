# motion-viewer

The viewer of the motion proof of concept. Its `picture` layer turns an episode header and its steps
into plain values of what is to be seen (`Painter` makes a `Picture`): poses of body and ghost,
arrows, and the ground tiles near a path. It has the maths and no rerun, so it is tested with
numbers.

`RerunRecorder` implements the `Recorder` of `motion-record` and writes the pictures to a stream of
rerun, with explicit times, below `/a` or `/b`. `layout` puts one or two episodes next to each other,
with the plot of the helper share below.
