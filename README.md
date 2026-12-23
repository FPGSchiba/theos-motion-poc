# theos-motion-poc

A proof of concept: can a physically simulated character in [Rapier](https://rapier.rs), trained with
PPO inside Rapier, follow animation clips, survive shoves, and need clearly less invisible help than an
untrained one? It answers that question for [Theos-Engine](https://github.com/FPGSchiba/Theos-Engine) and the
game *Tower of Theos*. It is not a library.

**Status:** being set up. See `docs/status.md`.

Built by Claude Code with superpowers, phase by phase, under the rules in `CLAUDE.md`. The phases, their
acceptance criteria and the questions the PoC answers are in `docs/specs/00-umbrella.md`.

## Licence

Code: MIT. Motion data is never committed and keeps its own licence (`data/LICENSES.md`).
