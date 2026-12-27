fn main() {
    let mut total: i64 = 0;
    for n in 0..1_000_000 {
        total += n % 97;
    }
    println!("{}", total);
}
