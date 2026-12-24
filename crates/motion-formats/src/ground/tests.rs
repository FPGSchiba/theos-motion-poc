use super::*;

fn bumpy(cell: f32, size: f32, seed: u64) -> Ground {
    Ground::Bumpy {
        friction: 0.8,
        height: 0.1,
        cell,
        size,
        seed,
    }
}

fn grid(ground: &Ground) -> HeightGrid {
    heights(ground)
        .expect("a valid ground")
        .expect("a bumpy ground has a grid")
}

fn paths(ground: &Ground) -> Vec<String> {
    match heights(ground) {
        Err(FormatError::Invalid(problems)) => problems.into_iter().map(|p| p.path).collect(),
        other => panic!("expected invalid, got {other:?}"),
    }
}

// AC: MP-01.6
#[test]
fn splitmix64_with_seed_zero_gives_the_known_values() {
    let first: Vec<u64> = SplitMix64(0).take(3).collect();
    assert_eq!(
        first,
        [
            0xE220_A839_7B1D_CDAF,
            0x6E78_9E6A_A1B9_65F4,
            0x06C4_5D18_8009_454F
        ]
    );
}

// AC: MP-01.6
#[test]
fn the_first_heights_of_a_fixed_grid_are_known() {
    // Computed apart from this code with a short Python script of the same rule, with the height
    // taken as the f32 0.1 widened to f64.
    let grid = grid(&bumpy(0.25, 1.0, 42));
    let first: Vec<f32> = (0..4).filter_map(|x| grid.at(x, 0)).collect();
    assert_eq!(
        first,
        [0.048_312_977, -0.068_017_92, -0.044_279_773, -0.031_161_858]
    );
}

// AC: MP-01.6
#[test]
fn a_grid_has_cells_plus_one_squared_points_within_the_height() {
    let grid = grid(&bumpy(0.25, 1.0, 7));
    assert_eq!(grid.cells, 4);
    assert!((grid.cell - 0.25).abs() < f32::EPSILON);
    assert_eq!(grid.heights.len(), 25);
    assert!(grid.heights.iter().all(|h| h.abs() <= 0.1));
    assert!(grid.heights.iter().any(|h| *h != 0.0));
}

// AC: MP-01.6
#[test]
fn points_go_by_z_in_the_outer_loop_and_x_in_the_inner_one() {
    let grid = grid(&bumpy(0.25, 1.0, 7));
    assert_eq!(grid.at(3, 0), Some(grid.heights[3]));
    assert_eq!(grid.at(0, 1), Some(grid.heights[5]));
    assert_eq!(grid.at(4, 4), Some(grid.heights[24]));
    assert_eq!(grid.at(5, 0), None);
    assert_eq!(grid.at(0, 5), None);
}

// AC: MP-01.6
#[test]
fn the_same_seed_gives_the_same_grid_and_another_seed_another() {
    let a = grid(&bumpy(0.25, 1.0, 7));
    assert_eq!(a, grid(&bumpy(0.25, 1.0, 7)));
    assert_ne!(a.heights, grid(&bumpy(0.25, 1.0, 8)).heights);
}

// AC: MP-01.6
#[test]
fn a_size_of_three_tenths_with_cells_of_a_tenth_is_three_cells() {
    assert_eq!(grid(&bumpy(0.1, 0.3, 1)).cells, 3);
}

// AC: MP-01.6
#[test]
fn a_flat_ground_has_no_grid() {
    assert_eq!(
        heights(&Ground::Flat { friction: 0.8 }).expect("valid"),
        None
    );
}

// AC: MP-01.6, MP-01.8
#[test]
fn an_invalid_ground_is_an_error_and_makes_no_grid() {
    assert_eq!(paths(&bumpy(0.0, 1.0, 1)), ["ground.Bumpy.cell"]);
    assert_eq!(paths(&bumpy(0.25, 1.1, 1)), ["ground.Bumpy.size"]);
    // 4097 cells: a size that would ask for hundreds of megabytes is refused before any work.
    assert_eq!(paths(&bumpy(1.0, 4097.0, 1)), ["ground.Bumpy.size"]);
    assert_eq!(paths(&bumpy(1e-30, 1e30, 1)), ["ground.Bumpy.size"]);
    assert_eq!(
        paths(&Ground::Flat { friction: -1.0 }),
        ["ground.Flat.friction"]
    );
}

// AC: MP-01.6, MP-01.8
#[test]
fn the_cell_count_takes_the_edges_and_refuses_what_is_no_count() {
    assert_eq!(cell_count(1.0, 4096.0), Some(4096));
    assert_eq!(cell_count(1.0, 4097.0), None);
    assert_eq!(cell_count(1.0, 1.0), Some(1));
    assert_eq!(cell_count(1.0, 0.4), None);
    assert_eq!(cell_count(1.0, 1.0005), Some(1));
    assert_eq!(cell_count(1.0, 1.002), None);
    assert_eq!(cell_count(0.0, 1.0), None);
    assert_eq!(cell_count(f32::NAN, 1.0), None);
    assert_eq!(cell_count(1.0, f32::INFINITY), None);
    assert_eq!(cell_count(-1.0, -4.0), None);
}
