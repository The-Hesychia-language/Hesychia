fn main() { let (sz, mx) = (1500i64, 200i64); let mut inside = 0i64;
 for py in 0..sz { let ci = 2.0 * py as f64 / sz as f64 - 1.0;
  for px in 0..sz { let cr = 2.5 * px as f64 / sz as f64 - 2.0; let (mut zr, mut zi, mut k) = (0.0f64, 0.0f64, 0i64);
   while k < mx && zr * zr + zi * zi <= 4.0 { let t = zr * zr - zi * zi + cr; zi = 2.0 * zr * zi + ci; zr = t; k += 1; }
   if k == mx { inside += 1; } } }
 println!("{}", inside); }
