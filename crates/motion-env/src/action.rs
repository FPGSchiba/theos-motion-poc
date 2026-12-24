//! Scaling a policy's output into the units of a layout.

use motion_formats::layout::Layout;

/// Why an output could not be scaled: a slice has the wrong length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ScaleError {
    /// The policy's output does not have one number per action component.
    #[error("the output has {found} numbers, the layout's actions {expected}")]
    Output {
        /// The length of the layout's action vector.
        expected: usize,
        /// The length of the output.
        found: usize,
    },
    /// The buffer for the scaled action does not have one number per action component.
    #[error("the action buffer has {found} numbers, the layout's actions {expected}")]
    Action {
        /// The length of the layout's action vector.
        expected: usize,
        /// The length of the buffer.
        found: usize,
    },
}

/// Clips each number of `output` to -1..1 and maps it to the range of its action component:
/// `low * (1 - t) + high * t` with `t = (x + 1) / 2`, so -1 and 1 give exactly `low` and `high`.
///
/// A NaN stays NaN; the caller checks for it. Both slices must have the length of the layout's
/// action vector. The layout must be valid, as
/// [`layout::load`](motion_formats::layout::load) checks: a component without a `low` or `high`
/// is left unwritten.
///
/// # Errors
/// [`ScaleError`] when `output` or `action` does not have the length of the action vector.
pub fn scale_action(layout: &Layout, output: &[f32], action: &mut [f32]) -> Result<(), ScaleError> {
    let expected = layout.action_size();
    if output.len() != expected {
        return Err(ScaleError::Output {
            expected,
            found: output.len(),
        });
    }
    if action.len() != expected {
        return Err(ScaleError::Action {
            expected,
            found: action.len(),
        });
    }
    let ranges = layout
        .actions
        .iter()
        .flat_map(|term| term.low.iter().zip(&term.high));
    for ((out, slot), (low, high)) in output.iter().zip(action.iter_mut()).zip(ranges) {
        let t = f32::midpoint(out.clamp(-1.0, 1.0), 1.0);
        *slot = low * (1.0 - t) + high * t;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use motion_formats::layout::{Action, Layout, Unit};
    use motion_formats::{FormatName, FormatVersion};

    use super::*;

    fn term(name: &str, low: &[f32], high: &[f32]) -> Action {
        Action {
            name: name.to_owned(),
            size: u32::try_from(low.len()).unwrap(),
            unit: Unit::One,
            components: (0..low.len()).map(|i| format!("c{i}")).collect(),
            low: low.to_vec(),
            high: high.to_vec(),
            description: String::new(),
        }
    }

    fn layout(actions: Vec<Action>) -> Layout {
        Layout {
            format: FormatName::default(),
            version: FormatVersion::default(),
            name: "test".to_owned(),
            layout_version: 1,
            observations: Vec::new(),
            actions,
        }
    }

    // AC: MP-05.1
    #[test]
    fn the_ends_of_the_range_are_exact() {
        let layout = layout(vec![term("a", &[-0.3], &[0.7])]);
        let mut action = [0.0_f32];
        scale_action(&layout, &[-1.0], &mut action).unwrap();
        assert_eq!(action[0].to_bits(), (-0.3_f32).to_bits());
        scale_action(&layout, &[1.0], &mut action).unwrap();
        assert_eq!(action[0].to_bits(), 0.7_f32.to_bits());
    }

    // AC: MP-05.1
    #[test]
    fn the_middle_and_values_beyond_the_range() {
        let layout = layout(vec![term("a", &[-2.0], &[10.0])]);
        let mut action = [0.0_f32];
        for (output, expected) in [
            (0.0, 4.0),
            (-5.0, -2.0),
            (1e30, 10.0),
            (f32::INFINITY, 10.0),
            (f32::NEG_INFINITY, -2.0),
        ] {
            scale_action(&layout, &[output], &mut action).unwrap();
            assert_eq!(action[0].to_bits(), f32::to_bits(expected), "{output}");
        }
    }

    // AC: MP-05.1
    #[test]
    fn a_nan_output_stays_nan() {
        let layout = layout(vec![term("a", &[-2.0], &[10.0])]);
        let mut action = [0.0_f32];
        scale_action(&layout, &[f32::NAN], &mut action).unwrap();
        assert!(action[0].is_nan());
    }

    // AC: MP-05.1
    #[test]
    fn every_component_uses_its_own_range() {
        let layout = layout(vec![
            term("a", &[0.0, -1.0], &[2.0, 1.0]),
            term("b", &[10.0], &[20.0]),
        ]);
        let mut action = [0.0_f32; 3];
        scale_action(&layout, &[1.0, -1.0, 0.0], &mut action).unwrap();
        assert_eq!(action, [2.0, -1.0, 15.0]);
    }

    // AC: MP-05.1
    #[test]
    fn a_wrong_length_is_an_error() {
        let layout = layout(vec![term("a", &[0.0, 0.0], &[1.0, 1.0])]);
        let mut action = [0.0_f32; 2];
        assert_eq!(
            scale_action(&layout, &[0.0; 3], &mut action),
            Err(ScaleError::Output {
                expected: 2,
                found: 3
            })
        );
        let mut action = [0.0_f32; 1];
        assert_eq!(
            scale_action(&layout, &[0.0; 2], &mut action),
            Err(ScaleError::Action {
                expected: 2,
                found: 1
            })
        );
    }
}
