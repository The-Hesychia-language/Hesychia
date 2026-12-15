use std::collections::HashMap;
fn main() { let mut d: HashMap<u64, u64> = HashMap::new(); let mut x: u64 = 42;
 for i in 0..1_000_000u64 { x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); d.insert((x >> 33) % 2_000_000, i); }
 let mut hits = 0u64; for k in 0..2_000_000u64 { if d.contains_key(&k) { hits += 1; } }
 println!("{} {}", d.len(), hits); }
