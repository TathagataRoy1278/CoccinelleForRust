use std::collections::BTreeSet;
use std::collections::HashMap;

type CNF<'a> = BTreeSet<BTreeSet<&'a str>>;

fn count_atoms<'a>(l: CNF<'a>) -> Vec<(&'a str,u32)> {
    let mut tbl = HashMap::new();
    // collect counts
    for x in l.iter().flatten() {
        match tbl.get_mut(&x) {
            None => { tbl.insert(&x,1); }
            Some(old) => { *old = *old + 1; }
        }
    };
    // convert to a vector (element, count)
    let mut res : Vec<(&'a str,u32)> = Vec::new();
    tbl.iter().for_each(|(&s,&ct)| res.insert(0,(s,ct)));
    // sort by counts
    res.sort_by(|(x1,ct1), (x2,ct2)| ct1.cmp(&ct2));
    res
}

fn extend<'a>(element : &'a str, res : BTreeSet<&'a str>, available : CNF<'a>)
    -> (BTreeSet<&'a str>, CNF<'a>)
 {
    let added : BTreeSet<&'a str> = BTreeSet::new();
    let available = available.clone();
    available
        .retain(|&l| l.contains(&element) || { l.iter().for_each(|&x| { added.insert(x); }); false });
    available.retain(|&l| !(l.is_subset(&added)));
    (added.union(&res).cloned().collect(),available)
}

