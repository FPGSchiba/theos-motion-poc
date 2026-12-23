// Inference probe: MLP, 300 inputs, 40 outputs, ReLU, f32, one thread. See ../README.md
use std::time::Instant;
const NETS: [(&str, &[usize]); 3] = [("s2x128", &[300, 128, 128, 40]), ("m3x512", &[300, 512, 512, 512, 40]), ("l1024", &[300, 1024, 1024, 512, 40])];

// Hand-written: y += x_i * row_i, four rows at a time so each output vector is loaded once per four inputs.
pub struct Hand { dims: Vec<usize>, w: Vec<f32>, a: Vec<f32>, b: Vec<f32> }
impl Hand {
    fn load(name: &str, d: &[usize]) -> Self {
        let raw = std::fs::read(format!("models/{name}.f32")).unwrap();
        let w = raw.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let m = *d.iter().max().unwrap();
        Hand { dims: d.to_vec(), w, a: vec![0.0; m], b: vec![0.0; m] }
    }
    fn one(&mut self, x: &[f32], y: &mut [f32]) {
        let mut off = 0;
        self.a[..x.len()].copy_from_slice(x);
        let l = self.dims.len() - 1;
        for k in 0..l {
            let (n, m) = (self.dims[k], self.dims[k + 1]);
            let w = &self.w[off..off + n * m];
            let out = &mut self.b[..m];
            out.copy_from_slice(&self.w[off + n * m..off + n * m + m]);
            let inp = &self.a[..n];
            for (xs, ws) in inp.chunks_exact(4).zip(w.chunks_exact(4 * m)) {
                let (w0, r) = ws.split_at(m); let (w1, r) = r.split_at(m); let (w2, w3) = r.split_at(m);
                let (x0, x1, x2, x3) = (xs[0], xs[1], xs[2], xs[3]);
                for ((((o, a), b), c), d) in out.iter_mut().zip(w0).zip(w1).zip(w2).zip(w3) { *o = x3.mul_add(*d, x2.mul_add(*c, x1.mul_add(*b, x0.mul_add(*a, *o)))); }
            }
            if k + 1 < l { for o in out.iter_mut() { *o = o.max(0.0); } }
            off += n * m + m;
            std::mem::swap(&mut self.a, &mut self.b);
        }
        y.copy_from_slice(&self.a[..y.len()]);
    }
    fn run(&mut self, x: &[f32], y: &mut [f32]) { for (x, y) in x.chunks_exact(300).zip(y.chunks_exact_mut(40)) { self.one(x, y); } }
}

fn input(n: usize, s: &mut u32) -> Vec<f32> { (0..n * 300).map(|_| { *s ^= *s << 13; *s ^= *s >> 17; *s ^= *s << 5; (*s as f32 / u32::MAX as f32) * 2.0 - 1.0 }).collect() }

fn bench(lib: &str, net: &str, batch: usize, cold: bool, f: &mut dyn FnMut(&[f32], &mut [f32])) {
    let mut s = 12345u32;
    let xs: Vec<Vec<f32>> = (0..16).map(|_| input(batch, &mut s)).collect();
    let mut y = vec![0.0f32; batch * 40];
    let iters = (if cold { 400 } else { 20000 } / batch.max(1)).clamp(200, 20000);
    let mut junk = vec![1u64; if cold { 4 << 20 } else { 1 }]; // 32 MB, pushes weights out of L1 and L2
    for i in 0..iters / 10 { f(&xs[i % 16], &mut y); }
    let mut t: Vec<f64> = (0..iters).map(|i| {
        if cold { for v in junk.iter_mut().step_by(8) { *v = v.wrapping_add(i as u64); } }
        let t0 = Instant::now(); f(&xs[i % 16], &mut y); let e = t0.elapsed().as_secs_f64() * 1e6; std::hint::black_box(&y); e
    }).collect();
    f(&xs[0], &mut y);
    t.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("{lib},{net},{batch},{},{:.2},{:.2},{:.2},{:.5}", if cold { "cold" } else { "warm" }, t[iters / 2], t[iters * 99 / 100], t[iters / 2] / batch as f64, y.iter().sum::<f32>());
}

fn main() {
    println!("lib,net,batch,cache,us_median,us_p99,us_median_per_character,checksum");
    #[cfg(feature = "libs")]
    let env = ort::environment::init_from(std::env::var("ORT_DYLIB_PATH").expect("ORT_DYLIB_PATH")).unwrap().with_telemetry(false).build().unwrap();
    for (name, d) in NETS {
        let mut h = Hand::load(name, d);
        for b in [1, 9, 64, 256, 1024] { bench("hand", name, b, false, &mut |x, y| h.run(x, y)); }
        for b in [1, 9] { bench("hand", name, b, true, &mut |x, y| h.run(x, y)); }
        #[cfg(feature = "libs")]
        libs(name, d, &env);
    }
}

#[cfg(feature = "libs")]
fn libs(name: &str, d: &[usize], env: &ort::environment::Environment) {
    use tract_onnx::prelude::*;
    let path = format!("models/{name}.onnx");
    for b in [1usize, 9] {
        let m = tract_onnx::onnx().model_for_path(&path).unwrap().with_input_fact(0, f32::fact([b, 300]).into()).unwrap().into_optimized().unwrap().into_runnable().unwrap();
        bench("tract", name, b, false, &mut |x, y| {
            let t = tract_ndarray::ArrayView2::from_shape((b, 300), x).unwrap().to_owned().into_tensor();
            let r = m.run(tvec!(t.into())).unwrap();
            y.copy_from_slice(r[0].to_plain_array_view::<f32>().unwrap().as_slice().unwrap());
        });
    }
    let mut s = ort::session::Session::builder(env).unwrap().with_intra_threads(1).unwrap().with_inter_threads(1).unwrap().commit_from_file(&path).unwrap();
    for b in [1usize, 9, 64, 256, 1024] {
        bench("ort", name, b, false, &mut |x, y| {
            let t = ort::value::TensorRef::from_array_view(([b, 300], x)).unwrap();
            let r = s.run(ort::inputs![t]).unwrap();
            y.copy_from_slice(r[0].try_extract_tensor::<f32>().unwrap().1);
        });
    }
    use candle_core::{Device, Tensor as CT};
    let raw: Vec<f32> = std::fs::read(format!("models/{name}.f32")).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    let mut off = 0;
    let layers: Vec<(CT, CT)> = d.windows(2).map(|p| {
        let w = CT::from_slice(&raw[off..off + p[0] * p[1]], (p[0], p[1]), &Device::Cpu).unwrap(); off += p[0] * p[1];
        let bi = CT::from_slice(&raw[off..off + p[1]], (1, p[1]), &Device::Cpu).unwrap(); off += p[1]; (w, bi)
    }).collect();
    for b in [1usize, 9] {
        bench("candle", name, b, false, &mut |x, y| {
            let mut t = CT::from_slice(x, (b, 300), &Device::Cpu).unwrap();
            for (i, (w, bi)) in layers.iter().enumerate() { t = t.matmul(w).unwrap().broadcast_add(bi).unwrap(); if i + 1 < layers.len() { t = t.relu().unwrap(); } }
            y.copy_from_slice(&t.flatten_all().unwrap().to_vec1::<f32>().unwrap());
        });
    }
}
