/*
(*
 * This file is part of Coccinelle, licensed under the terms of the GPL v2.
 * See copyright.txt in the Coccinelle source code for more information.
 * The Coccinelle source code can be obtained at http://coccinelle.lip6.fr
 *)

(* Issues:

1.  If a rule X depends on a rule Y (in a positive way), then we can ignore
    the constants in X.

2.  If a rule X contains a metavariable that is not under a disjunction and
    that is inherited from rule Y, then we can ignore the constants in X.

3.  If a rule contains a constant x in + code then subsequent rules that
    have it in - or context should not include it in their list of required
    constants.
*)

(* This doesn't do the . -> trick of get_constants for record fields, as
    that does not fit well with the recursive structure.  It was not clear
    that that was completely safe either, although eg putting a newline
    after the . or -> is probably unusual. *)
*/

use regex::Regex;
use std::collections::BTreeSet;
use std::ops::Deref;
use super::parse_cocci::Rule;
use super::wrap::Rnode;
use crate::{syntaxerror,commons::util::worktree};
use parser::SyntaxKind;

type Tag = SyntaxKind;

// -----------------------------------------------------------------------
// This phase collects everything.  One can then filter out what it not
// wanted

// True means nothing was found
// False should never drift to the top, it is the neutral element of or
// and an or is never empty

#[derive(Debug, Hash, PartialEq, Eq, PartialOrd, Ord, Clone)]
pub enum Combine {
    True,
    False,
    Elem(String),
    And(Box<BTreeSet<Combine>>),
    Or(Box<BTreeSet<Combine>>),
    Not(Box<Combine>),
}
use Combine::*;

static false_on_top_err: &str =
    &"No rules apply.  Perhaps your semantic patch doesn't contain any +/-/* code, or you have a failed dependency.";

fn str_concat_fn<T>(lst: &BTreeSet<T>, op: &dyn Fn(&T) -> String, bet: &str) -> String {
    let strs : Vec<String> = lst.into_iter().map(|x| op(x)).collect();
    strs.join(format!(" {} ", bet).as_str())
}

fn dep2c (dep: &Combine) -> String {
    match dep {
        And(l) => format!("({})", str_concat_fn(&l, &dep2c, &"&")),
        Or(l) => format!("({})", str_concat_fn(&l, &dep2c, &"|")),
        Not(x) => format!("!({})", dep2c(x)),
        Elem(x) => x.to_string(),
        False => String::from("false"),
        True => String::from("true")
    }
}

// ---------------------------------------------------------------------------------------
// interpretation for use with grep
// grep only does or

fn interpret_grep(strict: bool, x: &Combine) -> Option<BTreeSet<String>> {
    fn rec (collected: &mut BTreeSet<String>, strict: bool, cmb: &Combine) {
        match cmb {
            Elem(x) => { collected.insert(x.to_string()); }
            Not(_) => syntaxerror!(0, "not unexpected in grep arg"),
            And(l) | Or(l) =>
                for x in l.iter() {
                    rec(collected, strict, x);
                },
            True =>
                if strict {
                    syntaxerror!(0, "True should not be in the final result")
                }
                else {
                    collected.insert(String::from("True"));
                },
            False =>
                if strict {
                    syntaxerror!(0, false_on_top_err)
                }
                else {
                    collected.insert(String::from("False"));
                }
        }
    }
    match x {
        True => None,
        False if strict =>
            syntaxerror!(0, false_on_top_err),
        _ => {
            let mut collected = BTreeSet::new();
            rec(&mut collected, strict, x);
            Some(collected)
        }
    }
}

// ---------------------------------------------------------------------------------------
// interpretation for use with git grep

// convert to cnf, give up if the result is too complex
static max_cnf: usize = 5;

fn opt_union_set(longer: &mut BTreeSet<BTreeSet<String>>, shorter: BTreeSet<BTreeSet<String>>) {
    for x in shorter {
        if !(longer.iter().any(|y| x.is_subset(y))) {
            longer.insert(x);
        }
    }
}

fn mk_false() -> BTreeSet<BTreeSet<String>> {
    BTreeSet::from([BTreeSet::new()])
}

fn cnf (strict: bool, dep: &Combine) -> Result<BTreeSet<BTreeSet<String>>,()> {
    match dep {
        Elem(x) => Ok(BTreeSet::from([BTreeSet::from([x.to_string()])])),
        Not(_) => syntaxerror!(0, "not unexpected in coccigrep arg"),
        And(l) => {
            let l = l.deref();
            if l.is_empty() {
                syntaxerror!(0, "and should not be empty")
            }
            let mut res = BTreeSet::new();
            for x in l.iter() {
                opt_union_set(&mut res, cnf(strict, x)?)
            }
            Ok(res)
        }
        Or(l) => {
            let l = l.deref();
            let mut ors = Vec::new();
            for x in l {
                ors.push(cnf(strict, x)?)
            }
            let icount = ors.iter().filter(|x| x.len() <= 1).count();
            if icount > max_cnf {
                Err(())
            }
            else {
                if ors.len() == 0 {
                    Ok(mk_false())
                }
                else {
                    let fst = ors.swap_remove(0);
                    let mut prev = fst.clone();
                    for cur in ors {
                        let curval: Vec<BTreeSet<BTreeSet<String>>> =
                            cur.iter().map(|x| {
                                prev.iter().map(|y| {
                                    x.union(&y).cloned().collect()
                                }).collect()
                            }).collect();
                        // drain prev
                        prev.clear();
                        // prev is now empty; reuse it
                        for x in curval {
                            opt_union_set(&mut prev, x);
                        }
                    }
                    Ok(prev)
                }
            }
        }
        True => Ok(BTreeSet::new()),
        False => {
            if strict {
                syntaxerror!(0, false_on_top_err)
            }
            else {
                Ok(mk_false())
            }
        }
    }
}

fn optimize (l : BTreeSet<BTreeSet<String>>) -> BTreeSet<BTreeSet<String>> {
    let mut l = l.into_iter().map(|x| (x.len(), x)).collect::<Vec<(usize,BTreeSet<String>)>>();
    l.sort();
    l.reverse();
    let l = l.into_iter().map(|(_,x)| x).collect::<Vec<BTreeSet<String>>>();
    let mut res = BTreeSet::<BTreeSet<String>>::new();
    for cur in l {
        let mut seen = false;
        res.iter().for_each(|x| { if cur.is_subset(x) { seen = true } });
        if !seen {
            res.insert(cur);
        }
    }
    res
}

fn atoms (dep: &Combine) -> BTreeSet<String> {
    fn rec (dep: &Combine, acc: &mut BTreeSet<String>) {
        match dep {
            Elem(x) => { acc.insert(x.clone()); }
            Not(_) => syntaxerror!(0, "not unexpected in atoms"),
            And(l) | Or(l) => {
                for x in l.deref() {
                    rec(x, acc)
                }
            }
            True | False => {}
        }
    }
    let mut acc = BTreeSet::new();
    rec(dep, &mut acc);
    acc
}

fn wordify(x: &String) -> String {
        format!("\\b{}\\b", x.to_string())
}

fn tovecvec (l : &BTreeSet<BTreeSet<String>>) -> Vec<Vec<&String>> {
    l.into_iter().fold(Vec::new(),
                  |acc: Vec<Vec<&String>>, x: &BTreeSet<String>| {
                      let x = x.into_iter().fold(Vec::new(),
                                            |acc: Vec<&String>, x: &String| {
                                                acc.push(x);
                                                acc
                                            });
                      acc.push(x);
                      acc
                  })
}

fn interpret_cocci_git_grep (strict: bool, x: &Combine) -> Option<(Regex, Vec<Regex>, Vec<String>)> {
    match x {
        True => None,
        False if strict => syntaxerror!(0, false_on_top_err),
        _ => {
            let resfn = || { // allow use of ?
                fn orify(l: &BTreeSet<String>) -> Regex {
                    let str = str_concat_fn(l, &wordify, &"\\|");
                    Regex::new(str.as_str()).unwrap()
                }
                let res1: Regex = orify(&atoms(&x)); // all atoms
                let res = cnf(strict, x)?;
                let res = optimize(res);
                let res = /*Cocci_grep.split*/ tovecvec(&res); // Must fix!!!
                let res2: Vec<Regex> = res.iter().map(orify).collect(); // atoms in conjunction
                let res3: Vec<String> =
                    res.iter().map(|x| format!("\\( -e {} \\)", x.join(" -e "))).collect();
                Ok((res1,res2,res3))
            };
            match resfn() {
                Ok(x) => Some(x),
                Err(_) => None
            }
        }
    }
}

// ---------------------------------------------------------------------------------------

fn interpret_idutils(dep: Combine) -> Option<Combine> {
    match dep {
        True => None,
        x => Some(x)
    }
}

// ---------------------------------------------------------------------------------------

fn foldors(start: Combine, ors: BTreeSet<Combine>) -> Combine {
    let mut res = start;
    for x in ors {
        res = build_or(res, x);
    }
    res
}

fn build_and(x: Combine, y: Combine) -> Combine {
    if x == y {
        x
    }
    else {
        match (x,y) {
            (True,x) | (x,True) => x,
            (False,_x) | (_x,False) => False,
            (And(l1),And(l2)) => And(Box::new(l1.union(l2.deref()).cloned().collect())),
            (x,Or(l)) if l.deref().contains(&x) => x,
            (Or(l),x) if l.deref().contains(&x) => x,
            (Or(l1),Or(l2)) if !(l1.deref().intersection(l2.deref()).count() == 0) => {
                let l1 = l1.deref();
                let l2 = l2.deref();
                let inner =
                    build_and
                        (foldors(False, l1.difference(l2).cloned().collect()),
                         foldors(False, l2.difference(l1).cloned().collect()));
                foldors(inner, l1.intersection(l2).cloned().collect())
            }
            (x,And(l)) | (And(l),x) => {
                if l.deref().contains(&x) {
                    And(l)
                }
                else {
                    let l = l.deref();
                    let mut others: BTreeSet<Combine> =
                        l.iter().filter(|x| {if let Or(l) = x { !l.contains(x) } else { true }}).cloned().collect();
                    others.insert(x);
                    And(Box::new(others))
                }
            }
            (x,y) => And(Box::new(BTreeSet::<Combine>::from([x,y])))
        }
    }
}

fn foldands(start: Combine, ands: BTreeSet<Combine>) -> Combine {
    let mut res = start;
    for x in ands {
        res = build_and(res, x);
    }
    res
}

fn build_or(x: Combine, y: Combine) -> Combine {
    if x == y {
        x
    }
    else {
        match (x,y) {
            (True,_x) | (_x,True) => True,
            (False,x) | (x,False) => x,
            (Or(l1),Or(l2)) => Or(Box::new(l1.union(l2.deref()).cloned().collect())),
            (x,And(l)) if l.deref().contains(&x) => x,
            (And(l),x) if l.deref().contains(&x) => x,
            (And(l1),And(l2)) if !(l1.deref().intersection(l2.deref()).count() == 0) => {
                let l1 = l1.deref();
                let l2 = l2.deref();
                let inner =
                    build_and
                        (foldands(True, l1.difference(l2).cloned().collect()),
                         foldands(True, l2.difference(l1).cloned().collect()));
                foldands(inner, l1.intersection(l2).cloned().collect())
            }
            (x,Or(l)) | (Or(l),x) => {
                if l.deref().contains(&x) {
                    And(l)
                }
                else {
                    let l = l.deref();
                    let mut others: BTreeSet<Combine> =
                        l.iter().filter(|x| {if let And(l) = x { !l.contains(x) } else { true }}).cloned().collect();
                    others.insert(x);
                    Or(Box::new(others))
                }
            }
            (x,y) => Or(Box::new(BTreeSet::<Combine>::from([x,y])))
        }
    }
}

fn keep(x: String) -> Combine { Elem(x) }
fn drop(_: String) -> Combine { True }

fn find_constants(rule: &mut Rule, node: &mut Rnode) -> BTreeSet<String> {
    let res = BTreeSet::new();
    let mut work = |node: &mut Rnode| {
        if node.astnode.kind() == Tag::PATH_EXPR
           && node.wrapper.metatype != metatype::NoMeta {
            let varname = node.astnode.to_string();
            res.insert(&varname);
        }
    };
    worktree(&mut root, &mut work);
    res
}
