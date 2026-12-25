//! The triangles of the tiles are those of a Rapier height field. The ground here is synthetic.

use motion_formats::ground::{Ground, heights};
use motion_viewer::picture::GroundTiles;
use rapier3d::math::Vector;
use rapier3d::parry::shape::HeightField;
use rapier3d::parry::utils::Array2;

type Triangle = [[f32; 3]; 3];

fn close(a: &Triangle, b: &Triangle) -> bool {
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .all(|(p, q)| (p - q).abs() <= 1e-5)
}

// AC: MP-04.2
#[test]
fn the_triangles_are_those_of_rapier() {
    let ground = Ground::Bumpy {
        friction: 0.5,
        height: 0.3,
        cell: 0.5,
        size: 8.0,
        seed: 7,
    };
    let grid = heights(&ground).expect("valid").expect("bumpy");
    let side = grid.cells + 1;
    // Rapier's array is column-major with rows along z: the element (z, x) is at `z + x * side`.
    let mut data = vec![0.0; side * side];
    for z in 0..side {
        for x in 0..side {
            data[z + x * side] = grid.at(x, z).expect("inside");
        }
    }
    let field = HeightField::new(Array2::new(side, side, data), Vector::new(8.0, 1.0, 8.0));
    let mut theirs: Vec<Triangle> = Vec::new();
    for i in 0..grid.cells {
        for j in 0..grid.cells {
            let (a, b) = field.triangles_at(i, j);
            for t in [a, b].into_iter().flatten() {
                theirs.push([t.a, t.b, t.c].map(|p| [p.x, p.y, p.z]));
            }
        }
    }

    let mut tiles = GroundTiles::new(&ground).expect("valid");
    let mut ours: Vec<Triangle> = Vec::new();
    for x in -4..=4 {
        for z in -4..=4 {
            for tile in tiles.near(
                f32::from(i8::try_from(x).expect("small")),
                f32::from(i8::try_from(z).expect("small")),
            ) {
                for t in &tile.triangles {
                    ours.push(t.map(|i| tile.positions[i as usize]));
                }
            }
        }
    }

    assert_eq!(ours.len(), theirs.len());
    assert!(ours.iter().all(|o| theirs.iter().any(|t| close(o, t))));
    assert!(theirs.iter().all(|t| ours.iter().any(|o| close(o, t))));
}
