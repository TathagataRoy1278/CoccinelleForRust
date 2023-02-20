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
use std::ops::Deref;
use std::collections::BTreeSet;
use super::parse_cocci::Rule;
use super::wrap::{MetaVar, Rnode};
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
pub enum Combine<'a> {
    True,
    False,
    Elem(&'a str),
    And(Box<BTreeSet<Combine<'a>>>),
    Or(Box<BTreeSet<Combine<'a>>>),
    Not(Box<Combine<'a>>),
}
use Combine::*;

static false_on_top_err: &str =
    &"No rules apply.  Perhaps your semantic patch doesn't contain any +/-/* code, or you have a failed dependency.";

// str_concat_fn<T,F>(..., op: &F ...) where F: Fn(&T) -> String
fn str_concat_fn<T>(lst: &BTreeSet<T>, op: &dyn Fn(&T) -> String, bet: &str) -> String {
    let strs : Vec<String> = lst.iter().map(op).collect();
    strs.join(format!(" {} ", bet).as_str())
}

// TODO, redo this using a Display trait
fn dep2c<'a> (dep: &Combine<'a>) -> String {
    match dep {
        And(l) => format!("({})", str_concat_fn(&l, &dep2c, &"&")),
        Or(l) => format!("({})", str_concat_fn(&l, &dep2c, &"|")),
        Not(x) => format!("!({})", dep2c(x)),
        Elem(x) => x.to_string(),
        False => String::from("false"),
        True => String::from("true")
    }
}

// -------------------------------------------------------------------------
// interpretation for use with grep
// grep only does or

fn interpret_grep<'a>(strict: bool, x: &Combine<'a>) -> Option<BTreeSet<&'a str>> {
    fn rec<'a> (collected: &mut BTreeSet<&'a str>, strict: bool, cmb: &Combine<'a>) {
        match cmb {
            Elem(x) => { collected.insert(x); }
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
                    collected.insert(&String::from("True"));
                },
            False =>
                if strict {
                    syntaxerror!(0, false_on_top_err)
                }
                else {
                    collected.insert(&String::from("False"));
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

// -------------------------------------------------------------------------
// interpretation for use with git grep

// convert to cnf, give up if the result is too complex
static max_cnf: usize = 5;

fn opt_union_set<'a>(longer: &mut BTreeSet<BTreeSet<&'a str>>, shorter: BTreeSet<BTreeSet<&'a str>>) {
    for x in shorter {
        if !(longer.iter().any(|y| x.is_subset(y))) {
            longer.insert(x);
        }
    }
}

fn mk_false<'a>() -> BTreeSet<BTreeSet<&'a str>> {
    BTreeSet::from([BTreeSet::new()])
}

fn cnf<'a> (strict: bool, dep: &Combine<'a>) -> Result<BTreeSet<BTreeSet<&'a str>>,()> {
    match dep {
        Elem(x) => {
            let mut set: BTreeSet<&'a str> = BTreeSet::new();
            set.insert(x);
            let mut set2: BTreeSet<BTreeSet<&'a str>> = BTreeSet::new();
            set2.insert(set);
            Ok(set2)
        }
        Not(_) => syntaxerror!(0, "not unexpected in coccigrep arg"),
        And(l) => {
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
            let mut ors = Vec::new();
            let l = l.deref();
            for x in l {
                ors.push(cnf(strict, x)?)
            }
            let icount = ors.iter().filter(|x| x.len() > 1).count();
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
                        let curval: Vec<BTreeSet<BTreeSet<&'a str>>> =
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

fn optimize<'a> (l : BTreeSet<BTreeSet<&'a str>>) -> BTreeSet<BTreeSet<&'a str>> {
    let mut l = l.into_iter().map(|x| (x.len(), x)).collect::<Vec<(usize,BTreeSet<&'a str>)>>();
    l.sort();
    l.reverse();
    let l = l.into_iter().map(|(_,x)| x).collect::<Vec<BTreeSet<&'a str>>>();
    let mut res = BTreeSet::<BTreeSet<&'a str>>::new();
    for cur in l {
        let mut seen = false;
        res.iter().for_each(|x| { if cur.is_subset(x) { seen = true } });
        if !seen {
            res.insert(cur);
        }
    }
    res
}

fn atoms<'a> (dep: &Combine<'a>) -> BTreeSet<&'a str> {
    fn rec<'a> (dep: &Combine<'a>, acc: &mut BTreeSet<&'a str>) {
        match dep {
            Elem(x) => { acc.insert(x.clone()); }
            Not(_) => syntaxerror!(0, "not unexpected in atoms"),
            And(l) | Or(l) => {
                let l = l.deref();
                for x in l {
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

fn wordify<'a>(x: &'a &str) -> String {
        format!("\\b{}\\b", x.to_string())
}

fn orify<'a>(l: &BTreeSet<&'a str>) -> Regex {
    let str = str_concat_fn(l, &wordify, &"\\|");
    Regex::new(str.as_str()).unwrap()
}

fn interpret_cocci_git_grep<'a> (strict: bool, x: &Combine<'a>) ->
    Option<(Regex, Vec<Regex>, Vec<String>)> {
    match x {
        True => None,
        False if strict => syntaxerror!(0, false_on_top_err),
        _ => { // allow use of ?
            let res: Result<(Regex, Vec<Regex>, Vec<String>), ()> = (|| {
                let res1: Regex = orify(&atoms(&x)); // all atoms
                let res = cnf(strict, x)?;
                let res = optimize(res);
 // Must fix!!! let res = Cocci_grep.split res;
                let res2: Vec<Regex> = res.iter().map(orify).collect(); // atoms in conjunction
                let res3: Vec<String> =
                    res.iter().map(|x| {
                                   let x : Vec<String> =
                                       x.iter().map(|x| x.to_string()).collect();
                                   format!("\\( -e {} \\)", x.join(" -e ")) }).collect();
                Ok((res1,res2,res3))
            })();
            match res {
                Ok(x) => Some(x),
                Err(_) => None
            }
        }
    }
}

// -------------------------------------------------------------------------

fn interpret_idutils<'a>(dep: Combine<'a>) -> Option<Combine<'a>> {
    match dep {
        True => None,
        x => Some(x)
    }
}

// -------------------------------------------------------------------------

fn foldors<'a>(start: Combine<'a>, ors: BTreeSet<Combine<'a>>) -> Combine<'a> {
    let mut res = start;
    for x in ors {
        res = build_or(res, x);
    }
    res
}

fn build_and<'a>(x: Combine<'a>, y: Combine<'a>) -> Combine<'a> {
    if x == y {
        x
    }
    else {
        match (x,y) {
            (True,x) | (x,True) => x,
            (False,_x) | (_x,False) => False,
            (And(l1),And(l2)) => And(Box::new(l1.union(&*l2).cloned().collect())),
            (x,Or(l)) if l.contains(&x) => x,
            (Or(l),x) if l.contains(&x) => x,
            (Or(l1),Or(l2)) if !(l1.intersection(&*l2).count() == 0) => {
                let inner =
                    build_and
                        (foldors(False, l1.difference(&*l2).cloned().collect()),
                         foldors(False, l2.difference(&*l1).cloned().collect()));
                foldors(inner, l1.intersection(&*l2).cloned().collect())
            }
            (x,And(l)) | (And(l),x) => {
                if l.contains(&x) {
                    And(l)
                }
                else {
                    let mut others: BTreeSet<Combine<'a>> =
                        l.iter().filter(|x| {if let Or(l) = x { !l.contains(x) } else { true }}).cloned().collect();
                    others.insert(x);
                    And(Box::new(others))
                }
            }
            (x,y) => And(Box::new(BTreeSet::<Combine<'a>>::from([x,y])))
        }
    }
}

fn foldands<'a>(start: Combine<'a>, ands: BTreeSet<Combine<'a>>) -> Combine<'a> {
    let mut res = start;
    for x in ands {
        res = build_and(res, x);
    }
    res
}

fn build_or<'a>(x: Combine<'a>, y: Combine<'a>) -> Combine<'a> {
    if x == y {
        x
    }
    else {
        match (x,y) {
            (True,_x) | (_x,True) => True,
            (False,x) | (x,False) => x,
            (Or(l1),Or(l2)) => Or(Box::new(l1.union(&*l2).cloned().collect())),
            (x,And(l)) if l.contains(&x) => x,
            (And(l),x) if l.contains(&x) => x,
            (And(l1),And(l2)) if !(l1.intersection(&*l2).count() == 0) => {
                let inner =
                    build_and
                        (foldands(True, l1.difference(&*l2).cloned().collect()),
                         foldands(True, l2.difference(&*l1).cloned().collect()));
                foldands(inner, l1.intersection(&*l2).cloned().collect())
            }
            (x,Or(l)) | (Or(l),x) => {
                if l.contains(&x) {
                    And(l)
                }
                else {
                    let mut others: BTreeSet<Combine<'a>> =
                        l.iter().filter(|x| {if let And(l) = x { !l.contains(x) } else { true }}).cloned().collect();
                    others.insert(x);
                    Or(Box::new(others))
                }
            }
            (x,y) => Or(Box::new(BTreeSet::<Combine<'a>>::from([x,y])))
        }
    }
}

fn keep<'a>(x: &String) -> Combine<'a> { Elem(x) }
fn drop<'a>(_: &String) -> Combine<'a> { True }

fn find_constants<'a>(rule: &mut Rule) -> BTreeSet<&'a str> {
    let mut res = BTreeSet::new();
    let mut work = |node: &mut Rnode| {
        if node.astnode.kind() == Tag::PATH_EXPR
           && node.wrapper.metavar != MetaVar::NoMeta {
            let varname = node.astnode.to_string().as_str();
            res.insert(&varname);
        }
    };
    worktree(&mut rule.patch.minus, &mut work);
    res
}
