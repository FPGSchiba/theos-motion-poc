//! Tests of the ground tiles.

use std::collections::HashSet;

use super::*;

fn bumpy(cell: f32, size: f32) -> Ground {
    Ground::Bumpy {
        friction: 0.5,
        height: 0.4,
        cell,
        size,
        seed: 11,
    }
}

fn flat() -> Ground {
    Ground::Flat { friction: 0.5 }
}

fn ids(tiles: &[Tile]) -> HashSet<(i32, i32)> {
    tiles.iter().map(|t| (t.id.x, t.id.z)).collect()
}

#[test]
fn the_first_look_at_the_origin_of_a_flat_ground_gives_the_four_tiles_around_it() {
    let mut tiles = GroundTiles::new(&flat()).expect("valid");
    let first = tiles.near(0.0, 0.0);
    assert_eq!(first.len(), 4);
    assert_eq!(
        ids(&first),
        HashSet::from([(-1, -1), (-1, 0), (0, -1), (0, 0)])
    );
    assert_eq!(tiles.near(0.0, 0.0).len(), 0);
}

#[test]
fn a_flat_tile_has_two_cells_of_one_metre_at_height_zero_and_tile_zero_starts_at_the_origin() {
    let mut tiles = GroundTiles::new(&flat()).expect("valid");
    let first = tiles.near(0.0, 0.0);
    let tile = first
        .iter()
        .find(|t| t.id == TileId { x: 0, z: 0 })
        .expect("tile 0,0");
    assert_eq!(tile.positions.len(), 9);
    assert_eq!(tile.triangles.len(), 8);
    assert_eq!(tile.positions[0], [0.0, 0.0, 0.0]);
    assert_eq!(tile.positions[8], [2.0, 0.0, 2.0]);
    assert!(tile.normals.iter().all(|n| {
        n.iter()
            .zip([0.0, 1.0, 0.0])
            .all(|(a, b)| (a - b).abs() < 1e-9)
    }));
}

#[test]
fn a_path_away_and_back_adds_no_tile_twice() {
    let mut tiles = GroundTiles::new(&flat()).expect("valid");
    let mut seen = HashSet::new();
    for (x, z) in [
        (0.0, 0.0),
        (30.0, 0.0),
        (30.0, -9.0),
        (0.0, 0.0),
        (1.0, 1.0),
        (30.0, 0.0),
    ] {
        for tile in tiles.near(x, z) {
            assert!(seen.insert(tile.id), "{:?} came twice", tile.id);
        }
    }
    assert_eq!(tiles.near(0.0, 0.0).len(), 0);
}

#[test]
fn a_point_that_is_not_finite_or_absurdly_far_gives_no_tile() {
    for ground in [flat(), bumpy(1.0, 8.0)] {
        let mut tiles = GroundTiles::new(&ground).expect("valid");
        for (x, z) in [
            (f32::NAN, 0.0),
            (0.0, f32::NAN),
            (f32::INFINITY, 0.0),
            (0.0, f32::NEG_INFINITY),
            (1e38, 0.0),
            (0.0, -1e38),
            (1e38, 1e38),
        ] {
            assert!(tiles.near(x, z).is_empty(), "{x} {z}");
        }
    }
}

#[test]
fn a_flat_ground_ends_at_ten_kilometres() {
    let mut tiles = GroundTiles::new(&flat()).expect("valid");
    assert_eq!(tiles.near(20_000.0, 0.0).len(), 0);
    assert_ne!(tiles.near(9_999.5, 0.0).len(), 0);
    assert_ne!(tiles.near(-9_999.5, 0.0).len(), 0);
}

#[test]
fn a_cell_of_three_metres_gives_tiles_of_one_cell() {
    let mut tiles = GroundTiles::new(&bumpy(3.0, 9.0)).expect("valid");
    let found = tiles.near(0.0, 0.0);
    assert_ne!(found.len(), 0);
    for tile in &found {
        assert_eq!(tile.positions.len(), 4);
        assert_eq!(tile.triangles.len(), 2);
    }
}

#[test]
fn a_cell_of_a_tenth_gives_tiles_of_twenty_cells() {
    let mut tiles = GroundTiles::new(&bumpy(0.1, 8.0)).expect("valid");
    let found = tiles.near(0.0, 0.0);
    assert!(found.iter().all(|t| t.positions.len() == 21 * 21));
}

#[test]
fn four_thousand_ninety_six_cells_of_a_hundredth_give_tiles_of_two_hundred_cells() {
    let mut tiles = GroundTiles::new(&bumpy(0.01, 40.96)).expect("valid");
    let found = tiles.near(0.0, 0.0);
    assert_ne!(found.len(), 0);
    assert!(found.iter().all(|t| t.positions.len() == 201 * 201));
}

#[test]
fn the_last_tile_of_a_bumpy_ground_may_be_smaller() {
    // Five cells of 0.5 m: tiles of four cells, so the second tile has one.
    let mut tiles = GroundTiles::new(&bumpy(0.5, 2.5)).expect("valid");
    let found = tiles.near(0.0, 0.0);
    assert_eq!(ids(&found), HashSet::from([(0, 0), (0, 1), (1, 0), (1, 1)]));
    let size_of = |x, z| {
        found
            .iter()
            .find(|t| t.id == TileId { x, z })
            .map(|t| t.positions.len())
    };
    assert_eq!(size_of(0, 0), Some(25));
    assert_eq!(size_of(1, 0), Some(10));
    assert_eq!(size_of(1, 1), Some(4));
    let last = found
        .iter()
        .find(|t| t.id == TileId { x: 1, z: 1 })
        .expect("last");
    assert!((last.positions[3][0] - 1.25).abs() < 1e-6);
}

#[test]
fn a_point_ten_metres_beyond_the_edge_gives_no_tile() {
    let mut tiles = GroundTiles::new(&bumpy(0.5, 2.5)).expect("valid");
    assert_eq!(tiles.near(11.25, 0.0).len(), 0);
    assert_eq!(tiles.near(0.0, -11.25).len(), 0);
}

#[test]
fn a_ground_that_breaks_the_format_is_refused() {
    assert!(GroundTiles::new(&bumpy(1.0, 0.0)).is_err());
    assert!(GroundTiles::new(&bumpy(0.3, 1.0)).is_err());
}

fn all_tiles() -> Vec<Tile> {
    let mut tiles = GroundTiles::new(&bumpy(1.0, 6.0)).expect("valid");
    tiles.near(0.0, 0.0)
}

#[test]
fn two_neighbouring_tiles_agree_on_their_common_edge() {
    let found = all_tiles();
    let left = found
        .iter()
        .find(|t| t.id == TileId { x: 0, z: 0 })
        .expect("0,0");
    let right = found
        .iter()
        .find(|t| t.id == TileId { x: 1, z: 0 })
        .expect("1,0");
    let mut shared = 0;
    for (i, p) in left.positions.iter().enumerate() {
        for (j, q) in right.positions.iter().enumerate() {
            if (p[0] - q[0]).abs() < 1e-9 && (p[2] - q[2]).abs() < 1e-9 {
                shared += 1;
                assert_eq!(p, q);
                assert_eq!(left.normals[i], right.normals[j]);
            }
        }
    }
    assert_eq!(shared, 3);
}

#[test]
fn every_normal_has_length_one_and_points_up() {
    for tile in all_tiles() {
        assert_eq!(tile.normals.len(), tile.positions.len());
        for n in &tile.normals {
            let length = n.iter().map(|v| v * v).sum::<f32>().sqrt();
            assert!((length - 1.0).abs() < 1e-5, "{n:?}");
            assert!(n[1] > 0.0, "{n:?}");
        }
    }
}
