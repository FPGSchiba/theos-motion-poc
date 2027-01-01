//! The results files of a comparison, and what must agree between them.

use std::collections::BTreeSet;

use motion_formats::physics::PhysicsSettings;
use motion_formats::results::{Physics, Question, Results};

use crate::error::CompareError;
use crate::find;

/// A results file that was read.
#[derive(Debug, Clone)]
pub struct Source {
    /// The path of the file, for messages and the report.
    pub file: String,
    /// The SHA-256 of the file.
    pub sha256: String,
    /// What the file holds.
    pub results: Results,
}

/// The two sides of the comparison: R1 (P08, no learning) and R3 (P10, learned).
#[derive(Debug, Clone)]
pub struct Sides {
    r1: Source,
    r3: Source,
    physics: PhysicsSettings,
}

impl Sides {
    /// The two sides, when they belong together.
    ///
    /// An R1 without a best helper share is accepted here: it has a verdict of its own.
    ///
    /// # Errors
    /// A file of another question, other physics settings, or an R3 that was measured against
    /// another R1.
    pub fn new(r1: Source, r3: Source) -> Result<Self, CompareError> {
        check_question(&r1, Question::R1)?;
        check_question(&r3, Question::R3)?;
        let physics = settings(&r1)?.clone();
        check_physics(&r3, &physics, &r1.file)?;
        check_baseline(&r1, &r3)?;
        Ok(Self { r1, r3, physics })
    }

    /// The results of R1.
    #[must_use]
    pub fn r1(&self) -> &Source {
        &self.r1
    }

    /// The results of R3.
    #[must_use]
    pub fn r3(&self) -> &Source {
        &self.r3
    }

    /// The physics settings that both sides have.
    #[must_use]
    pub fn physics(&self) -> &PhysicsSettings {
        &self.physics
    }
}

/// Everything that is judged: both sides, R2, what was said about the ten scenes, and R4.
#[derive(Debug, Clone)]
pub struct Inputs {
    sides: Sides,
    r2: Source,
    look: Option<Source>,
    r4: Option<Source>,
}

impl Inputs {
    /// The inputs, when they belong together. Without `look` the preference is open.
    ///
    /// # Errors
    /// A file of another question or with other physics settings than the sides.
    pub fn new(sides: Sides, r2: Source, look: Option<Source>) -> Result<Self, CompareError> {
        check_question(&r2, Question::R2)?;
        check_physics(&r2, &sides.physics, &sides.r1.file)?;
        if let Some(look) = &look {
            check_question(look, Question::R3)?;
            check_physics(look, &sides.physics, &sides.r1.file)?;
        }
        Ok(Self {
            sides,
            r2,
            look,
            r4: None,
        })
    }

    /// The same inputs with the results of R4, which is optional: without them its measures are not
    /// judged.
    ///
    /// # Errors
    /// A file of another question or with other physics settings than the sides.
    pub fn with_r4(self, r4: Source) -> Result<Self, CompareError> {
        check_question(&r4, Question::R4)?;
        check_physics(&r4, &self.sides.physics, &self.sides.r1.file)?;
        Ok(Self {
            r4: Some(r4),
            ..self
        })
    }

    /// The two sides.
    #[must_use]
    pub fn sides(&self) -> &Sides {
        &self.sides
    }

    /// The results of R2.
    #[must_use]
    pub fn r2(&self) -> &Source {
        &self.r2
    }

    /// The judgement of the ten scenes, if there is one.
    #[must_use]
    pub fn look(&self) -> Option<&Source> {
        self.look.as_ref()
    }

    /// The results of R4, if they are given.
    #[must_use]
    pub fn r4(&self) -> Option<&Source> {
        self.r4.as_ref()
    }

    /// The seeds of every file, sorted, each once.
    #[must_use]
    pub fn seeds(&self) -> Vec<u64> {
        let files = [&self.sides.r1, &self.r2, &self.sides.r3];
        let seeds: BTreeSet<u64> = files
            .into_iter()
            .chain(&self.look)
            .chain(&self.r4)
            .flat_map(|source| source.results.seeds.iter().copied())
            .collect();
        seeds.into_iter().collect()
    }
}

fn check_question(source: &Source, needed: Question) -> Result<(), CompareError> {
    let found = source.results.question;
    if found == Some(needed) {
        return Ok(());
    }
    Err(CompareError::Question {
        file: source.file.clone(),
        found,
        needed,
    })
}

fn settings(source: &Source) -> Result<&PhysicsSettings, CompareError> {
    match &source.results.physics {
        Physics::Rapier(settings) => Ok(settings),
        Physics::NotUsed { reason } => Err(CompareError::NoPhysics {
            file: source.file.clone(),
            reason: reason.clone(),
        }),
    }
}

/// `physics` are the settings of the file `other`.
fn check_physics(
    source: &Source,
    physics: &PhysicsSettings,
    other: &str,
) -> Result<(), CompareError> {
    check_same_physics(&source.file, settings(source)?, physics, other)
}

/// `found` are the settings of `file`, and `physics` those of the file `other`.
pub(crate) fn check_same_physics(
    file: &str,
    found: &PhysicsSettings,
    physics: &PhysicsSettings,
    other: &str,
) -> Result<(), CompareError> {
    let keys = found.differences(physics);
    if keys.is_empty() {
        return Ok(());
    }
    Err(CompareError::Physics {
        file: file.to_owned(),
        other: other.to_owned(),
        keys,
    })
}

/// R3 names the helper share it was measured against, which must be that of this R1.
fn check_baseline(r1: &Source, r3: &Source) -> Result<(), CompareError> {
    let Some(best) = find::at_most_one(r1, "best_helper_share", &[])? else {
        return Ok(());
    };
    let named = find::one(r3, "r1_best_helper_share", &[])?;
    // One is a copy of the other, so they are equal to the last bit.
    if named.value.total_cmp(&best.value).is_eq() {
        return Ok(());
    }
    Err(CompareError::OtherBaseline {
        file: r3.file.clone(),
        found: named.value,
        r1_file: r1.file.clone(),
        share: best.value,
    })
}
