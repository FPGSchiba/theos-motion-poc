# motion-formats

The file formats of the motion proof of concept (contract P01): body, clip, layout, episode,
strike report, scene and results. Each format is one module with its types and a validator.

Shared code: `error` (`FormatError`, `Problem`), `envelope` (`Format`, `FormatName`,
`FormatVersion`), `text` (load and save RON and JSON) and `checks` (rules every validator uses).
Shared maths: `angles` (joint angles and reachable rotations) and `kinematics` (`part_poses`, where
every part is).
The contracts themselves are described in `docs/contracts/`.
