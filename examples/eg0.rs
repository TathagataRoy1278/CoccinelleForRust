// ...existing code...
#![allow(unused)]

struct Data {
    value: i32,
}

impl Data {
    fn new(v: i32) -> Self {
        Self { value: v }
    }
    fn do_something(&self) -> i32 {
        self.value + 1
    }
    fn do_something_else(&self) -> i32 {
        self.value + 2
    }
}

fn process_batch(items: &[Data]) -> i32 {
    let mut sum = 0;
    for x in items {
        sum += x.do_something();
    }
    sum
}

fn process_nested(items: &[Data]) -> i32 {
    let mut total = 0;
    for x in items {
        total += x.do_something();
        if x.value % 2 == 0 {
            total += x.do_something();
        } else {
            total += x.do_something();
        }
    }
    total
}

fn pipeline(a: &Data, b: &Data) -> i32 {
    let p1 = a.do_something();
    let p2 = b.do_something();
    let p3 = a.do_something() + b.do_something();
    p1 + p2 + p3
}

fn map_reduce(items: &[Data]) -> i32 {
    items
        .iter()
        .map(|x| x.do_something())
        .zip(items.iter().map(|x| x.do_something()))
        .map(|(a, b)| a + b + items[0].do_something())
        .sum()
}

fn complex(items: &[Data]) -> i32 {
    let mut acc = 0;
    for (i, x) in items.iter().enumerate() {
        acc += x.do_something();
        acc += (i as i32) * x.do_something();
        let tmp = || x.do_something();
        acc += tmp();
        acc += if i % 3 == 0 {
            x.do_something()
        } else {
            x.do_something()
        };
    }
    acc
}

fn higher_order(f: impl Fn(&Data) -> i32, x: &Data) -> i32 {
    f(x) + x.do_something()
}

fn table(items: &[Data]) -> Vec<i32> {
    items
        .iter()
        .flat_map(|x| [x.do_something(), x.do_something(), x.do_something()].into_iter())
        .collect()
}

fn main() {
    let xs: Vec<Data> = (0..50).map(Data::new).collect();
    let a = Data::new(10);
    let b = Data::new(20);

    let _ = process_batch(&xs);
    let _ = process_nested(&xs);
    let _ = pipeline(&a, &b);
    let _ = map_reduce(&xs);
    let _ = complex(&xs);
    let _ = higher_order(|x| x.do_something(), &a);
    let _ = table(&xs);

    let mut total = 0;
    for x in &xs {
        total += x.do_something();
        total += x.do_something();
        total += x.do_something();
    }
    for x in &xs {
        total += x.do_something();
        total += x.do_something();
    }
    println!("{}", total + a.do_something() + b.do_something());
}
