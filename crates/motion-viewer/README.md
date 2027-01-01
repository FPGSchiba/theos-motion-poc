# motion-viewer

The viewer of the motion proof of concept. Its `picture` layer turns an episode header and its steps
into plain values of what is to be seen (`Painter` makes a `Picture`): poses of body and ghost,
arrows, and the ground tiles near a path. It has the maths and no rerun, so it is tested with
numbers.

Of this workspace only `motion-cli` may depend on it, so that simulation and training never pull in
rerun; a test in `motion-record` checks that.

`RerunRecorder` implements the `Recorder` of `motion-record` and writes the pictures to a stream of
rerun, with explicit times, below `/a` or `/b`. `send_layout` puts one or two episodes next to each
other, with the plot of the helper share below. The camera of each 3D view follows the body of its
episode. The layout replaces the one a running viewer has from an earlier replay, changes made by
hand included.

Do not record a running episode into a stream made with rerun's own `.save()`: when the disk is
full, closing that stream can hang forever. Write it with the `FileRecorder` of `motion-record` and
replay the file.

`write_rrd` replays one or two episode files into an `.rrd`, which appears only when it is complete.
Each episode is a `Titled` file: its view is named after its side and the name given
(`Titled::by_file_name` gives the file name).
`open_viewer` opens one with `uvx`, in the version of the SDK, and waits until the viewer is closed.
When a viewer is already open, rerun hands the recording to it and returns at once; everything is
sent before it returns. It needs [uv](https://docs.astral.sh/uv/); the first start downloads about
200 MB.

## Looking at episodes

```text
cargo run -p motion-cli -- replay <EPISODE> [SECOND] [--save <FILE.rrd>]
```

The body is blue and the pose its motor targets ask for is transparent orange. The red arrow beside
the pelvis is the helper force and the green ones are the contacts; one metre stands for the weight
of the body. A part that is not finite is hidden until it is finite again.

Two synthetic episodes to try it with, one of them with an arm that is NaN for five seconds:

```text
cargo run -p motion-viewer --example synthetic_episodes -- <FOLDER> [SECONDS]
```

## Usage data

The viewer of rerun sends anonymous usage data by default. This turns it off for your user:

```text
uvx --from rerun-sdk==0.47.0 rerun analytics disable
```
