# motion-metrics

The metrics of the motion proof of concept (phase P07): they read episode records and give
numbers such as the helper share, falls per minute, joint position error, foot sliding and the
speed of the limbs.

An [`Episode`](src/episode.rs) holds one episode in memory. `broken` finds an episode that cannot
be measured. Each metric is a module of its own that gives totals for one episode; the totals of
all episodes of a point are added before a value is computed.

[`measure`](src/measure.rs) does this for files: it reads a list of scenes and a folder of
episodes, or asks its caller for one episode per scene, groups the episodes into points and gives
the values of a results file. The poses to compare an episode with (`joint_error`,
`pelvis_drift`) come from the caller too, by the header of the episode, so this crate does not
depend on clips.
