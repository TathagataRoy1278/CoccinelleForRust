use std::collections::BTreeSet;
use std::collections::HashMap;

type Clause<'a> = BTreeSet<&'a str>;
type CNF<'a> = BTreeSet<Clause<'a>>;

fn count_atoms<'a>(l: &CNF<'a>) -> Vec<(&'a str,u32)> {
    let mut tbl = HashMap::new();
    // collect counts
    for &x in l.iter().flatten() {
        match tbl.get_mut(x) {
            None => { tbl.insert(x,1); }
            Some(old) => { *old = *old + 1; }
        }
    };
    // convert to a vector (element, count)
    let mut res : Vec<(&'a str,u32)> = tbl.into_iter().collect();
    // sort by counts
    res.sort_by(|(_,ct1), (_,ct2)| ct1.cmp(ct2));
    res
}

fn extend<'a>(element : &'a str, res : &mut Clause<'a>, available : &mut CNF<'a>) {
    let mut added : Clause<'a> = BTreeSet::new();
    available
        .retain(|l| !(l.contains(element)) || { l.iter().for_each(|x| { added.insert(x); }); false });
    available.retain(|l| !(l.is_subset(&added)));
    res.extend(added);
}

fn leftres_rightres<'a>(front : Vec<((&'a str,u32),usize)>, back : Vec<((&'a str,u32),usize)>,
                        available : &mut CNF<'a>) -> (Clause<'a>,Clause<'a>) {
    let mut leftres : Clause<'a> = BTreeSet::new();
    let mut rightres : Clause<'a> = BTreeSet::new();
    front.iter().enumerate().
        for_each(|(pos,&((f,_),nf))| {
                 let ((b,_),nb) = back[pos];
                 if available.is_empty() {
                     return (); // abort the for_each
                 }
                 else {
                     if nf < nb {
                         extend(f, &mut leftres, available);
                         extend(b, &mut rightres, available);
                     }
                     else if nf == nb {
                           leftres.extend(available.iter().flatten());
                           return ();
//                         available.iter().flatten().for_each(|&x| { leftres.insert(x); });
                     }
                 } } );
    (leftres,rightres)
}

fn split<'a>(l : &CNF<'a>) -> CNF<'a> {
    let mut tbl = count_atoms(l);
    let mut pretbl : Vec<&'a str> = Vec::new();
    tbl.retain(|&(s,ct)| ct > 1 || { pretbl.insert(0,&s); false} );
    let mut available = l.clone();
    // run extend
    let mut preres : CNF<'a> = CNF::new();
    for f in pretbl.iter() {
        let mut res = BTreeSet::new();
        extend(f, &mut res, &mut available);
        if !(res.is_empty()) {
            preres.insert(res);
        }
    };
    // make indices explicit in tbl
    let ltbl : Vec<_> = tbl.into_iter().enumerate().map(|(pos,e)| (e,pos)).collect();
    let mut rtbl = ltbl.clone();
    rtbl.reverse();
    let (leftres,rightres) = leftres_rightres(ltbl,rtbl,&mut available);
    if !leftres.is_empty() { preres.insert(leftres); }
    if !rightres.is_empty() { preres.insert(rightres); }
    preres
}
