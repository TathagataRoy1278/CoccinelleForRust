use n::Nonexistant;
use regex::Regex;

struct Type1 {
    a: usize,
}

fn tt(a: Regex) {}

fn main() {
    let a = Regex::new(r"test").unwrap();
    let b = Type1 { a: 1 };
    let c: Nonexistant = 0;

    tt(1);
    tt(a);

    ne(c);

    tt(b);
    println!("Hello, world!");
}
