# motion-viewer

The viewer of the motion proof of concept. Its `picture` layer turns an episode header and its steps
into plain values of what is to be seen (`Painter` makes a `Picture`): poses of body and ghost,
arrows, and the ground tiles near a path. It has the maths and no rerun, so it is tested with
numbers.

`RerunRecorder` implements the `Recorder` of `motion-record` and writes the pictures to a stream of
rerun, with explicit times, below `/a` or `/b`. `layout` puts one or two episodes next to each
other, with the plot of the helper share below.

`write_rrd` replays one or two episode files into an `.rrd`, which appears only when it is complete.
`open_viewer` opens one with `uvx`, in the version of the SDK, and waits until the viewer is closed.
When a viewer is already open, rerun hands the recording to it and returns at once; everything is
sent before it returns. It needs [uv](https://docs.astral.sh/uv/); the first start downloads about
200 MB.

The viewer of rerun sends anonymous usage data by default. `uvx --from rerun-sdk==0.47.0 rerun
analytics disable` turns it off for your user.
