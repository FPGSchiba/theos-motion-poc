// Ragdoll probe for stage 7. 15 bodies, 14 joints, 32 driven degrees of freedom (+6 free root).
// Modes: `time`, `strike`, `hash`. See ../README.md
use rapier3d::parry::utils::Array2;
use rapier3d::prelude::*;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Impulse, Multi }

// name, parent, half-length(m), radius(m), mass(kg), joint anchor in world rest pose, centre in world rest pose,
// axis the capsule lies along (0=x,1=y,2=z), hinge?, kp, kd, max torque
struct Part { parent: Option<usize>, hl: f32, r: f32, m: f32, anchor: [f32; 3], c: [f32; 3], ax: u8, hinge: bool, kp: f32, kd: f32, tmax: f32 }
const fn p(parent: Option<usize>, hl: f32, r: f32, m: f32, anchor: [f32; 3], c: [f32; 3], ax: u8, hinge: bool, kp: f32, kd: f32, tmax: f32) -> Part {
    Part { parent, hl, r, m, anchor, c, ax, hinge, kp, kd, tmax }
}
// Rest pose: standing, arms hanging, facing +z. About 70 kg, 1.75 m. Gains in the range of DeepMimic's humanoid.
const PARTS: [Part; 15] = [
    p(None,     0.08, 0.10, 11.0, [0.0, 0.95, 0.0], [0.0, 0.95, 0.0], 0, false, 0.0, 0.0, 0.0),          // 0 pelvis
    p(Some(0),  0.14, 0.13, 25.0, [0.0, 1.05, 0.0], [0.0, 1.25, 0.0], 1, false, 1000.0, 100.0, 200.0),   // 1 chest
    p(Some(1),  0.04, 0.09, 5.0,  [0.0, 1.50, 0.0], [0.0, 1.64, 0.0], 1, false, 100.0, 10.0, 50.0),      // 2 head
    p(Some(1),  0.12, 0.045, 2.0, [-0.2, 1.42, 0.0], [-0.22, 1.27, 0.0], 1, false, 400.0, 40.0, 100.0),  // 3 L upper arm
    p(Some(3),  0.10, 0.04, 1.2,  [-0.22, 1.12, 0.0], [-0.22, 0.99, 0.0], 1, true, 300.0, 30.0, 60.0),   // 4 L fore arm
    p(Some(4),  0.03, 0.04, 0.5,  [-0.22, 0.85, 0.0], [-0.22, 0.78, 0.0], 1, false, 50.0, 5.0, 20.0),    // 5 L hand
    p(Some(1),  0.12, 0.045, 2.0, [0.2, 1.42, 0.0], [0.22, 1.27, 0.0], 1, false, 400.0, 40.0, 100.0),    // 6 R upper arm
    p(Some(6),  0.10, 0.04, 1.2,  [0.22, 1.12, 0.0], [0.22, 0.99, 0.0], 1, true, 300.0, 30.0, 60.0),     // 7 R fore arm
    p(Some(7),  0.03, 0.04, 0.5,  [0.22, 0.85, 0.0], [0.22, 0.78, 0.0], 1, false, 50.0, 5.0, 20.0),      // 8 R hand
    p(Some(0),  0.15, 0.065, 6.5, [-0.10, 0.90, 0.0], [-0.10, 0.70, 0.0], 1, false, 500.0, 50.0, 200.0), // 9 L thigh
    p(Some(9),  0.15, 0.05, 3.2,  [-0.10, 0.49, 0.0], [-0.10, 0.29, 0.0], 1, true, 500.0, 50.0, 150.0),  // 10 L shin
    p(Some(10), 0.08, 0.04, 1.0,  [-0.10, 0.08, 0.0], [-0.10, 0.04, 0.05], 2, false, 400.0, 40.0, 90.0), // 11 L foot
    p(Some(0),  0.15, 0.065, 6.5, [0.10, 0.90, 0.0], [0.10, 0.70, 0.0], 1, false, 500.0, 50.0, 200.0),   // 12 R thigh
    p(Some(12), 0.15, 0.05, 3.2,  [0.10, 0.49, 0.0], [0.10, 0.29, 0.0], 1, true, 500.0, 50.0, 150.0),    // 13 R shin
    p(Some(13), 0.08, 0.04, 1.0,  [0.10, 0.08, 0.0], [0.10, 0.04, 0.05], 2, false, 400.0, 40.0, 90.0),   // 14 R foot
];

enum J { I(ImpulseJointHandle), M(MultibodyJointHandle) }
struct Doll { b: Vec<RigidBodyHandle>, j: Vec<Option<J>>, phase: f32 }

fn v(a: [f32; 3]) -> Vector { Vector::new(a[0], a[1], a[2]) }

fn doll(w: &mut PhysicsWorld, o: Vector, kind: Kind, fixed_root: bool, phase: f32) -> Doll {
    let mut b = vec![];
    let mut js: Vec<Option<J>> = vec![];
    for (i, q) in PARTS.iter().enumerate() {
        let t = if i == 0 && fixed_root { RigidBodyBuilder::fixed() } else { RigidBodyBuilder::dynamic() };
        let rb = t.translation(o + v(q.c)).can_sleep(false).build();
        let mut a = [0.0; 3];
        a[q.ax as usize] = q.hl;
        let col = ColliderBuilder::capsule_from_endpoints(-v(a), v(a), q.r).mass(q.m).friction(0.9);
        let (h, _) = w.insert(rb, col);
        b.push(h);
        js.push(q.parent.map(|pa| {
            let locked = if q.hinge { JointAxesMask::LOCKED_REVOLUTE_AXES } else { JointAxesMask::LOCKED_SPHERICAL_AXES };
            // Hinges turn about joint-local X, which is world X in the rest pose: no frame rotation needed.
            let mut jb = GenericJointBuilder::new(locked)
                .local_anchor1(v(q.anchor) - v(PARTS[pa].c))
                .local_anchor2(v(q.anchor) - v(q.c))
                .contacts_enabled(false);
            let axes: &[JointAxis] = if q.hinge { &[JointAxis::AngX] } else { &[JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ] };
            for &ax in axes {
                jb = jb.motor_model(ax, MotorModel::ForceBased).motor_position(ax, 0.0, q.kp, q.kd).motor_max_force(ax, q.tmax);
            }
            let jd = jb.build();
            match kind {
                Kind::Impulse => J::I(w.impulse_joints.insert(b[pa], h, jd, true)),
                Kind::Multi => J::M(w.multibody_joints.insert(b[pa], h, jd, true).expect("multibody joint")),
            }
        }));
    }
    Doll { b, j: js, phase }
}

fn set_target(w: &mut PhysicsWorld, d: &Doll, i: usize, ax: JointAxis, t: f32) {
    let q = &PARTS[i];
    match d.j[i].as_ref().unwrap() {
        J::I(h) => { w.impulse_joints.get_mut(*h, true).unwrap().data.set_motor_position(ax, t, q.kp, q.kd); }
        J::M(h) => { let (m, l) = w.multibody_joints.get_mut(*h).unwrap(); m.link_mut(l).unwrap().joint.data.set_motor_position(ax, t, q.kp, q.kd); }
    }
}

// Gait-like targets, 1.5 Hz; negative X rotation swings a hanging limb forward (+z).
fn gait(i: usize, t: f32) -> f32 {
    let s = (std::f32::consts::TAU * 1.5 * t).sin();
    match i { 9 => -0.5 * s, 12 => 0.5 * s, 10 => 0.5 + 0.5 * s, 13 => 0.5 - 0.5 * s, 3 => 0.5 * s, 6 => -0.5 * s, 4 | 7 => -0.8, 11 | 14 => 0.15 * s, _ => 0.0 }
}

fn hinge_angle(w: &PhysicsWorld, d: &Doll, i: usize) -> f32 {
    let a = w.bodies[d.b[PARTS[i].parent.unwrap()]].rotation();
    let b = w.bodies[d.b[i]].rotation();
    let r = a.inverse() * *b;
    2.0 * r.x.atan2(r.w)
}
fn gap(w: &PhysicsWorld, d: &Doll) -> f32 {
    (1..15).map(|i| {
        let q = &PARTS[i]; let pa = q.parent.unwrap();
        let x = w.bodies[d.b[pa]].position().transform_point(v(q.anchor) - v(PARTS[pa].c));
        let y = w.bodies[d.b[i]].position().transform_point(v(q.anchor) - v(q.c));
        (x - y).length()
    }).fold(0.0, f32::max)
}

fn ground(w: &mut PhysicsWorld) {
    // 40 x 40 m, 0.25 m cells, random bumps of up to +-5 cm on gentle 0.3 m waves (xorshift, fixed seed).
    let n = 161;
    let mut s: u32 = 0x9E3779B9;
    let mut h = Vec::with_capacity(n * n);
    for i in 0..n { for j in 0..n {
        s ^= s << 13; s ^= s >> 17; s ^= s << 5;
        let r = (s as f32 / u32::MAX as f32) * 0.10 - 0.05;
        h.push(r + 0.3 * ((i as f32) * 0.05).sin() * ((j as f32) * 0.06).cos());
    } }
    w.insert_collider(ColliderBuilder::heightfield(Array2::new(n, n, h), Vector::new(40.0, 1.0, 40.0)).friction(0.9), None);
}

fn pct(v: &mut Vec<f64>, q: f64) -> f64 { v.sort_by(|a, b| a.partial_cmp(b).unwrap()); v[((v.len() - 1) as f64 * q) as usize] }

struct Cfg { kind: Kind, hz: usize, sub: usize, warm: bool, n: usize, moving: bool }
fn ccd_off() -> bool { std::env::var("CCD_OFF").is_ok() }

fn run(c: &Cfg, seconds: usize) -> (Vec<f64>, f32, f32, f32, bool, u64) {
    let mut w = PhysicsWorld::new();
    w.integration_parameters.dt = 1.0 / c.hz as f32;
    w.integration_parameters.num_solver_iterations = c.sub;
    w.integration_parameters.warmstart_joints = c.warm;
    if ccd_off() { w.integration_parameters.max_ccd_substeps = 0; }
    ground(&mut w);
    let side = (c.n as f32).sqrt().ceil() as usize;
    let mut ds = vec![];
    for k in 0..c.n {
        let o = Vector::new((k % side) as f32 * 2.0 - side as f32, 0.5, (k / side) as f32 * 2.0 - side as f32);
        ds.push(doll(&mut w, o, c.kind, false, k as f32 * 0.37));
    }
    let per = c.hz / 60;
    let mut ts = vec![];
    let (mut mg, mut ms, mut se, mut ne, mut ok) = (0.0f32, 0.0f32, 0.0f64, 0u64, true);
    let mut t = 0.0f32;
    for f in 0..seconds * 60 {
        let t0 = Instant::now();
        if c.moving { for d in &ds { for i in [3, 4, 6, 7, 9, 10, 11, 12, 13, 14] { set_target(&mut w, d, i, JointAxis::AngX, gait(i, t + d.phase)); } } }
        for _ in 0..per { w.step(); }
        let e = t0.elapsed().as_secs_f64() * 1e3;
        t += 1.0 / 60.0;
        if f >= 60 {
            ts.push(e);
            for d in &ds {
                mg = mg.max(gap(&w, d));
                for &h in &d.b { let b = &w.bodies[h]; let s = b.linvel().length(); if !s.is_finite() { ok = false } ms = ms.max(s); }
                for i in [4, 7, 10, 13] { let g = if c.moving { gait(i, t - 1.0 / 60.0 + d.phase) } else { 0.0 }; let x = hinge_angle(&w, d, i) - g; se += (x * x) as f64; ne += 1; }
            }
        }
    }
    let mut hash = 0xcbf29ce484222325u64;
    for d in &ds { for &h in &d.b { let p = w.bodies[h].translation(); for x in [p.x, p.y, p.z] { hash = (hash ^ x.to_bits() as u64).wrapping_mul(0x100000001b3); } } }
    (ts, mg, ms, (se / ne as f64).sqrt() as f32, ok, hash)
}

// Joint gap per frame and doll: median, 99th percentile, max (mm).
fn gaps(kind: Kind, hz: usize, sub: usize) {
    let mut w = PhysicsWorld::new();
    w.integration_parameters.dt = 1.0 / hz as f32;
    w.integration_parameters.num_solver_iterations = sub;
    if ccd_off() { w.integration_parameters.max_ccd_substeps = 0; }
    ground(&mut w);
    let mut ds = vec![];
    for k in 0..9 { ds.push(doll(&mut w, Vector::new((k % 3) as f32 * 2.0 - 3.0, 0.5, (k / 3) as f32 * 2.0 - 3.0), kind, false, k as f32 * 0.37)); }
    let mut g = vec![]; let mut t = 0.0;
    for f in 0..660 {
        for d in &ds { for i in [3, 4, 6, 7, 9, 10, 11, 12, 13, 14] { set_target(&mut w, d, i, JointAxis::AngX, gait(i, t + d.phase)); } }
        for _ in 0..hz / 60 { w.step(); }
        t += 1.0 / 60.0;
        if f >= 60 { for d in &ds { g.push(gap(&w, d) as f64 * 1e3); } }
    }
    println!("{:?},{hz},{sub},{},{:.2},{:.2},{:.2}", kind, !ccd_off(), pct(&mut g, 0.5), pct(&mut g, 0.99), pct(&mut g, 1.0));
}

// One doll dropped 5 cm onto a flat floor, gait targets. Prints pelvis and head position over time.
fn drop_test(kind: Kind, hz: usize, sub: usize) {
    let mut w = PhysicsWorld::new();
    w.integration_parameters.dt = 1.0 / hz as f32;
    w.integration_parameters.num_solver_iterations = sub;
    w.insert_collider(ColliderBuilder::cuboid(20.0, 0.5, 20.0).translation(Vector::new(0.0, -0.5, 0.0)).friction(0.9), None);
    let d = doll(&mut w, Vector::new(0.0, 0.05, 0.0), kind, false, 0.0);
    let mut ts = vec![];
    for f in 1..=660 {
        let t0 = Instant::now();
        let t = (f - 1) as f32 / 60.0;
        for i in [3, 4, 6, 7, 9, 10, 11, 12, 13, 14] { set_target(&mut w, &d, i, JointAxis::AngX, gait(i, t)); }
        for _ in 0..hz / 60 { w.step(); }
        if f > 60 { ts.push(t0.elapsed().as_secs_f64() * 1e3); }
        if [15, 30, 45, 60, 90].contains(&f) {
            let (a, b) = (w.bodies[d.b[0]].translation(), w.bodies[d.b[2]].translation());
            println!("rapier-{:?},{hz},{sub},{:.2},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}", kind, f as f32 / 60.0, a.x, a.y, a.z, b.x, b.y, b.z);
        }
    }
    println!("# rapier-{:?} flat floor, 1 doll, {hz} Hz, {sub} iterations: median {:.3} ms, p99 {:.3} ms per 1/60 s", kind, pct(&mut ts, 0.5), pct(&mut ts, 0.99));
}

// Two grabs: doll hangs by one hand from a fixed ledge; doll sits on a 400 kg dynamic mount that is thrown up and down.
fn attach(kind: Kind, hz: usize, sub: usize, ride: bool) {
    let mut w = PhysicsWorld::new();
    w.integration_parameters.dt = 1.0 / hz as f32;
    w.integration_parameters.num_solver_iterations = sub;
    let d = doll(&mut w, Vector::ZERO, kind, false, 0.0);
    let (part, at) = if ride { (0usize, Vector::new(0.0, 0.85, 0.0)) } else { (8, Vector::new(0.22, 0.75, 0.0)) };
    let other = if ride {
        let h = w.insert(RigidBodyBuilder::dynamic().translation(Vector::new(0.0, 0.45, 0.0)).gravity_scale(0.0).lock_rotations().can_sleep(false).build(), ColliderBuilder::cuboid(0.02, 0.02, 0.7).mass(400.0)).0; h
    } else { w.insert_body(RigidBodyBuilder::fixed().translation(at)) };
    let oc = w.bodies[other].translation();
    let mut j = GenericJointBuilder::new(JointAxesMask::LOCKED_SPHERICAL_AXES).local_anchor1(at - oc).local_anchor2(at - v(PARTS[part].c)).contacts_enabled(false);
    if ride { for a in [JointAxis::AngX, JointAxis::AngY, JointAxis::AngZ] { j = j.motor_model(a, MotorModel::ForceBased).motor_position(a, 0.0, 800.0, 80.0); } }
    w.insert_impulse_joint(other, d.b[part], j.build());
    let (mut g, mut inner, mut ms) = (vec![], 0.0f32, 0.0f32);
    let mut t = 0.0f32;
    for f in 0..600 {
        if ride { let b = &mut w.bodies[other]; b.set_linvel(Vector::new(0.0, 1.2 * (std::f32::consts::TAU * 2.0 * t).cos(), 0.0), true); }
        else { for i in [3, 4, 9, 10, 12, 13] { set_target(&mut w, &d, i, JointAxis::AngX, gait(i, t)); } }
        for _ in 0..hz / 60 { w.step(); }
        t += 1.0 / 60.0;
        if f > 30 {
            let x = w.bodies[other].position().transform_point(at - oc); let y = w.bodies[d.b[part]].position().transform_point(at - v(PARTS[part].c));
            g.push((x - y).length() as f64 * 1e3); inner = inner.max(gap(&w, &d));
            for &h in &d.b { ms = ms.max(w.bodies[h].linvel().length()); }
        }
    }
    println!("{},{:?},{hz},{sub},{:.2},{:.2},{:.2},{ms:.1}", if ride { "ride" } else { "hang" }, kind, pct(&mut g, 0.5), pct(&mut g, 1.0), inner * 1e3);
}

fn strike(kind: Kind, hz: usize, sub: usize, warm: bool) {
    // Root fixed, no ground. Guard pose for 1 s, then one command: right arm straight forward.
    let mut w = PhysicsWorld::new();
    w.integration_parameters.dt = 1.0 / hz as f32;
    w.integration_parameters.num_solver_iterations = sub;
    w.integration_parameters.warmstart_joints = warm;
    let d = doll(&mut w, Vector::ZERO, kind, true, 0.0);
    set_target(&mut w, &d, 6, JointAxis::AngX, 0.4);
    set_target(&mut w, &d, 7, JointAxis::AngX, -2.0);
    let mut sp: Vec<(f32, Vector)> = vec![];
    for k in 0..hz * 2 {
        if k == hz { set_target(&mut w, &d, 6, JointAxis::AngX, -1.5); set_target(&mut w, &d, 7, JointAxis::AngX, 0.0); }
        w.step();
        sp.push(((k + 1) as f32 / hz as f32 - 1.0, w.bodies[d.b[8]].linvel()));
    }
    let at = |t: f32| { let i = ((t + 1.0) * hz as f32).round() as usize - 1; sp[i].1 };
    let (mut vm, mut tm, mut dir) = (0.0, 0.0, Vector::ZERO);
    for &(t, s) in &sp { if t > 0.0 && s.length() > vm { vm = s.length(); tm = t; dir = s / vm; } }
    // Peak acceleration from finite differences: at the step rate, and averaged over 1/60 s windows.
    let mut a1 = 0.0f32; for x in sp.windows(2) { if x[1].0 > 0.0 { a1 = a1.max((x[1].1 - x[0].1).length() * hz as f32); } }
    let mut a60 = 0.0f32; for k in 0..59 { let (p, q) = (k as f32 / 60.0, (k + 1) as f32 / 60.0); a60 = a60.max((at(q) - at(p)).length() * 60.0); }
    let elev = dir.y.asin().to_degrees();
    println!("{:?},{hz},{sub},{warm},{vm:.2},{:.1},{elev:.1},{a1:.0},{a60:.0},{:.2}", kind, tm * 1e3, gap(&w, &d) * 1e3);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("time") => {
            println!("joints,hz,solver_iter,warmstart_joints,n,targets,ms_median,ms_p99,ms_max,max_joint_gap_mm,max_body_speed_ms,hinge_rms_err_rad,finite");
            for moving in [true, false] { for kind in [Kind::Impulse, Kind::Multi] { for (hz, sub) in [(60, 1), (60, 4), (60, 8), (120, 1), (120, 4), (240, 1), (240, 4)] {
                for warm in [false, true] {
                    if warm && kind == Kind::Multi { continue }
                    for n in [1, 9, 30] {
                        if !moving && n != 9 { continue }
                        let c = Cfg { kind, hz, sub, warm, n, moving };
                        let (mut ts, g, s, e, ok, _) = run(&c, 11);
                        let (m, p9) = (pct(&mut ts, 0.5), pct(&mut ts, 0.99));
                        println!("{:?},{hz},{sub},{warm},{n},{},{m:.3},{p9:.3},{:.3},{:.1},{s:.1},{e:.3},{ok}", kind, if moving { "gait" } else { "hold" }, ts.last().unwrap(), g * 1e3);
                    }
                }
            } } }
        }
        Some("strike") => {
            println!("joints,hz,solver_iter,warmstart_joints,peak_fist_speed_ms,time_of_peak_ms,peak_dir_elevation_deg,peak_acc_step,peak_acc_60hz_window,end_gap_mm");
            for kind in [Kind::Multi, Kind::Impulse] { for (hz, sub) in [(60, 1), (60, 4), (60, 8), (120, 1), (120, 4), (240, 1), (240, 4), (960, 1), (1920, 4)] { for warm in [false, true] { if warm && kind == Kind::Multi { continue } strike(kind, hz, sub, warm) } } }
        }
        Some("gap") => {
            println!("joints,hz,solver_iter,ccd,gap_median_mm,gap_p99_mm,gap_max_mm");
            for kind in [Kind::Impulse, Kind::Multi] { for (hz, sub) in [(60, 1), (60, 4), (60, 8), (120, 4), (240, 1), (240, 4)] { gaps(kind, hz, sub); } }
        }
        Some("drop") => {
            println!("engine,hz,solver_iter,t,pelvis_x,pelvis_y,pelvis_z,head_x,head_y,head_z");
            for (kind, hz, sub) in [(Kind::Impulse, 60, 4), (Kind::Impulse, 240, 1), (Kind::Impulse, 240, 4), (Kind::Multi, 240, 1), (Kind::Multi, 60, 1), (Kind::Multi, 60, 4), (Kind::Multi, 240, 4), (Kind::Multi, 960, 4)] { drop_test(kind, hz, sub); }
        }
        Some("attach") => {
            println!("case,joints,hz,solver_iter,grab_gap_median_mm,grab_gap_max_mm,worst_body_joint_gap_mm,max_body_speed_ms");
            for ride in [false, true] { for kind in [Kind::Impulse, Kind::Multi] { for (hz, sub) in [(60, 1), (60, 4), (60, 8), (120, 4), (240, 4)] { attach(kind, hz, sub, ride); } } }
        }
        Some("hash") => {
            for kind in [Kind::Impulse, Kind::Multi] {
                let c = Cfg { kind, hz: 60, sub: 4, warm: false, n: 9, moving: true };
                let mut r = run(&c, 11); println!("{:?} hash={:016x} median_ms={:.3}", kind, r.5, pct(&mut r.0, 0.5));
                let r2 = run(&c, 11); println!("{:?} hash={:016x} same_in_process={}", kind, r2.5, r.5 == r2.5);
            }
        }
        _ => eprintln!("time | gap | strike | drop | attach | hash"),
    }
}
