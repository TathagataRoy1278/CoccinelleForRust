use std::collections::BTreeSet;
use std::collections::HashMap;

type Clause<'a> = BTreeSet<&'a str>;
type CNF<'a> = BTreeSet<Clause<'a>>;

fn count_atoms<'a>(l: &CNF<'a>) -> Vec<(&'a str,u32)> {
    let mut tbl = HashMap::new();
    // collect counts
    for &x in l.into_iter().flatten() {
        tbl.entry(x).and_modify(|counter| *counter += 1).or_insert(1);
    };
    // convert to a vector (element, count)
    let mut res : Vec<(&'a str,u32)> = tbl.into_iter().collect();
    // sort by counts
    res.sort_by_key(|(_,ct)| *ct); // why does * eliminate a lifetime error?
    res
}

fn extend<'a>(element : &'a str, res : &mut Clause<'a>, available : &mut CNF<'a>) {
    let mut added : Clause<'a> = BTreeSet::new();
    available
        .retain(|l| !(l.contains(element)) || { l.iter().for_each(|x| { added.insert(x); }); false });
    available.retain(|l| !(l.is_subset(&added)));
    res.extend(added);
}

fn leftres_rightres<'a>(ltbl : &mut dyn Iterator<Item = ((&'a str,u32),usize)>,
			rtbl : &mut dyn Iterator<Item = ((&'a str,u32),usize)>,
                        available : &mut CNF<'a>) -> (Clause<'a>,Clause<'a>) {
    let mut leftres : Clause<'a> = BTreeSet::new();
    let mut rightres : Clause<'a> = BTreeSet::new();
    let mut l = ltbl.zip(rtbl);
    l.try_for_each (|(((f,_),nf),((b,_),nb))| {
        if available.is_empty() {
            Err(())
        }
        else {
            if nf < nb {
                extend(f, &mut leftres, available);
                extend(b, &mut rightres, available);
                Ok(())
            }
            else if nf == nb {
                leftres.extend(available.iter().flatten());
                Err(())
            }
            else { Err(()) }
        } } );
    (leftres,rightres)
}

fn split<'a>(l : &CNF<'a>) -> CNF<'a> {
    let mut tbl = count_atoms(l);
    let mut available = l.clone();
    // run extend
    let mut preres : CNF<'a> = CNF::new();
    tbl.retain(|&(f,ct)| ct > 1 || {
        let mut res = BTreeSet::new();
        extend(f, &mut res, &mut available);
        if !(res.is_empty()) {
            preres.insert(res);
        };
        false
    } );
    // make indices explicit in tbl
    let i = tbl.into_iter(); // can't be into_iter because we use it twice?
    let mut ltbl = i.enumerate().map(|(pos,e)| (e,pos));
    let mut rtbl = ltbl.clone().rev();
    let (leftres,rightres) = leftres_rightres(&mut ltbl,&mut rtbl,&mut available);
    if !leftres.is_empty() { preres.insert(leftres); }
    if !rightres.is_empty() { preres.insert(rightres); }
    preres
}
