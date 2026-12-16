fn main() { let n = 1_000_000usize; let mut v: Vec<u64> = Vec::new(); let mut x: u64 = 42;
 for _ in 0..n { x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); v.push(x >> 33); }
 v.sort(); println!("{} {} {}", v[0], v[n / 2], v[n - 1]); }
