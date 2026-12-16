use std::fmt::Write;
fn main() { let mut s = String::new(); for i in 0..3_000_000i64 { write!(s, "item-{};", i).unwrap(); } println!("{}", s.len()); }
