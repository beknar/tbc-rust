use tbc_simulation::movement::{move_with_walls, Vec2, Wall};

fn v(x: f64, y: f64) -> Vec2 {
    Vec2::new(x, y)
}

fn wall(x1: f64, y1: f64, x2: f64, y2: f64) -> Wall {
    Wall::new(v(x1, y1), v(x2, y2)).unwrap()
}

fn near(a: Vec2, b: Vec2) {
    assert!((a.x - b.x).abs() < 1e-9, "{a:?} != {b:?}");
    assert!((a.y - b.y).abs() < 1e-9, "{a:?} != {b:?}");
}

#[test]
fn large_sweeps_stop_at_nearest_wall_in_both_directions() {
    let walls = [wall(20.0, -10.0, 21.0, 10.0), wall(5.0, -10.0, 6.0, 10.0)];
    let forward = move_with_walls(v(0.0, 0.0), v(1.0, 0.0), 100.0, 10.0, 1.0, &walls).unwrap();
    assert_eq!(forward, v(4.0, 0.0));
    let backward = move_with_walls(v(30.0, 0.0), v(-1.0, 0.0), 100.0, 10.0, 1.0, &walls).unwrap();
    assert_eq!(backward, v(22.0, 0.0));
    let vertical = move_with_walls(
        v(0.0, 0.0),
        v(0.0, 1.0),
        100.0,
        10.0,
        1.0,
        &[wall(-10.0, 5.0, 10.0, 6.0)],
    )
    .unwrap();
    assert_eq!(vertical, v(0.0, 4.0));
}

#[test]
fn sliding_tangency_and_two_wall_corner() {
    let walls = [wall(5.0, -20.0, 6.0, 20.0), wall(-20.0, 7.0, 20.0, 8.0)];
    let slide = move_with_walls(v(0.0, 0.0), v(1.0, 1.0), 10.0, 0.8, 1.0, &walls).unwrap();
    near(slide, v(4.0, 8.0 / 2.0_f64.sqrt()));
    let corner = move_with_walls(slide, v(1.0, 1.0), 10.0, 1.0, 1.0, &walls).unwrap();
    assert_eq!(corner, v(4.0, 6.0));
    let stuck = move_with_walls(corner, v(1.0, 1.0), 10.0, 1.0, 1.0, &walls).unwrap();
    assert_eq!(stuck, corner);
    let away = move_with_walls(corner, v(-1.0, 0.0), 2.0, 1.0, 1.0, &walls).unwrap();
    assert_eq!(away, v(2.0, 6.0));
}

#[test]
fn repeated_steps_match_single_step_in_free_space_and_along_wall() {
    let wall = [wall(5.0, -100.0, 6.0, 100.0)];
    for walls in [&[][..], &wall[..]] {
        let start = v(0.0, 0.0);
        let single = move_with_walls(start, v(1.0, 1.0), 10.0, 2.0, 1.0, walls).unwrap();
        let mut stepped = start;
        for _ in 0..20 {
            stepped = move_with_walls(stepped, v(1.0, 1.0), 10.0, 0.1, 1.0, walls).unwrap();
        }
        near(stepped, single);
        assert_eq!(
            single,
            move_with_walls(start, v(1.0, 1.0), 10.0, 2.0, 1.0, walls).unwrap()
        );
    }
}

#[test]
fn wall_endpoint_uses_square_footprint_and_allows_edge_contact() {
    let walls = [wall(5.0, 5.0, 6.0, 6.0)];
    assert_eq!(
        move_with_walls(v(0.0, 4.5), v(1.0, 0.0), 10.0, 1.0, 1.0, &walls).unwrap(),
        v(4.0, 4.5)
    );
    assert_eq!(
        move_with_walls(v(0.0, 4.0), v(1.0, 0.0), 10.0, 1.0, 1.0, &walls).unwrap(),
        v(10.0, 4.0)
    );
}
