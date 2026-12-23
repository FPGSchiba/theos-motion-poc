# Research behind this PoC

Summary of a research pass of December 2026 on learned, physically simulated character motion for
Theos-Engine. Background only; the umbrella spec is binding. Figures marked *measured* come from the
probes in `reference/probes/`, run on a 2-core cloud VM, not on the target PC.

## The idea

A simulated body follows animation clips through motors in its joints. Reinforcement learning
(PPO) teaches it to stay upright and on course where the clip alone fails: bumps, shoves, odd
starts. Animation sets the style, physics makes the body react. ARC Raiders (Embark Studios, 2025)
shipped this for its legged robots: a network per task, switched by a behaviour tree, with
animator-made clips as a style reference
([80.lv](https://80.lv/articles/inside-the-magic-of-machine-learning-that-powers-enemy-ai-in-arc-raiders),
[4Gamer, GDC 2026](https://www.4gamer.net/games/609/G060942/20260312064/)).

## What the research found

| Finding | Source |
|---|---|
| Tracking methods (DeepMimic, ADD) follow fast motion more closely than adversarial style methods (AMP): over 11 clips, AMP's mean speed error was about 2.5 times ADD's | [MimicKit, 2025–26](https://arxiv.org/html/2510.13794v4) |
| A user-controlled simulated human ran at 60 Hz physics for 0.34 ms per character on one CPU thread | [DReCon, 2019](https://theorangeduck.com/media/uploads/other_stuff/DReCon.pdf) |
| Imitation alone hit a strike target 19 % of the time; with a task reward 99 % within 0.2 m | [DeepMimic, 2018](https://arxiv.org/pdf/1804.02717) |
| Published universal trackers reach 3–5 cm mean joint error on unseen motion | [PHC, 2023](https://arxiv.org/pdf/2305.06456), [MaskedMimic, 2024](https://arxiv.org/pdf/2409.14393) |
| People notice foot sliding below 21 mm in most conditions | [Prazak et al., 2011](https://diglib.eg.org/handle/10.2312/SCA.SCA11.287-294) |
| Nine 15-part dolls in Rapier 0.36.1, impulse joints, 60 Hz, 8 solver iterations: 0.83 ms per frame; 99th-percentile joint gap 4 mm (14 mm with the default 4 iterations) | *measured* |
| Small policy networks run faster on the CPU than on the GPU at a handful of characters: a 3×512 network took 0.13–0.19 ms for nine characters on one thread | *measured* |
| The same strike was 14 % faster after the Rapier 0.35 solver change; pin the version | *measured* |
| Without learning, a walking doll stayed up only while a helper force carried 70–97 % of its weight, depending on settings | *measured* |
| No published full-body policy trained in or moved to Rapier was found | search, Dec 2026 |

## Why train inside Rapier

Policies learn the quirks of their simulator. Transfer between simulators ranges from nearly
perfect to useless in published robotics work
([PolySim, 2025](https://arxiv.org/html/2510.01708v1)). In the probes, coarse step settings inside
Rapier moved a body further than switching to MuJoCo did. Training inside Rapier removes the
question, at the cost of fewer parallel environments than a GPU simulator.

## Motion data licences

Many popular research sets forbid commercial use or machine-learning training: AMASS, LAFAN1, the
Bandai Namco sets, Mixamo (fine as plain clips, not for training), ActorCore. Usable for a sold game,
in our reading (not legal advice): 100STYLE (CC BY 4.0), Quaternius animation libraries (CC0), own
recordings.

## Open at the start

1. Does a policy trained in Rapier at 60 Hz stay calm and upright? (R2, R3)
2. How much invisible help does a body need without learning, with real clips? (R1)
3. How exactly can a learned strike be timed? No published figure was found. (R4)
