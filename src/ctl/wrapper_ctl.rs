use std::rc::Rc;

use itertools::Itertools;
use ra_parser::SyntaxKind;

use crate::{
    commons::info::{L_BROS, R_BROS},
    ctl::ctl_ast::{Direction, Strict},
    dprintln,
    engine::ctl_cocci::{ArgList, ArgListElem, AstType, BoundValue, Predicate},
    parsing_cocci::ast0::{MetavarName, Snode},
};

use super::{
    ctl_ast::{GenericCtl, GenericSubst, Modif},
    ctl_engine::{Pred, Subs},
};

// pub type WrappedCtl<Pred, Mvar> = GenericCtl<(Pred, Modif<Mvar>), Mvar, usize>;

#[derive(Clone, PartialEq, Eq)]
pub enum WrappedBinding<Value> {
    ClassicVal(Value),
    PredVal(Modif),
}

// pub fn wrap_label(f: impl Fn(<Predicate as Pred>::ty) -> Vec<(usize, SubstitutionList)>) {
//     fn oldlabelfn(p: Pre) {

//     }

// }

type CTL = GenericCtl<
    <Predicate as Pred>::ty,
    <Rc<GenericSubst<MetavarName, BoundValue>> as Subs>::Mvar,
    Vec<String>,
>;

macro_rules! aux {
    ($a: expr, $b: expr, $c: expr, $d: expr, $e: expr) => {
        aux($a, $b, $c, $d, $e, Connector::CAX, WrapperOptions::None, false)
    };
    ($a: expr, $b: expr, $c: expr, $d: expr, $e: expr, FAST_TRACK) => {
        aux($a, $b, $c, $d, $e, Connector::CAX, WrapperOptions::None, true)
    };
    ($a: expr, $b: expr, $c: expr, $d: expr, $e: expr, $f: expr, $g: expr) => {
        aux($a, $b, $c, $d, $e, $f, $g, false)
    };
}

impl CTL {
    pub fn add_paren(self, name: String) -> Box<Self> {
        let p = Box::new(CTL::Pred(Predicate::Paren(MetavarName::new(name), false)));
        Box::new(self).and(p)
    }
}

fn dots_has_mv(dots: &Snode) -> bool {
    dots.children[1].is_metavar()
}

enum Connector {
    CAX,
    NIL,
    CEX,
    _CAG,
}

impl Connector {
    fn apply(self, tail: Box<CTL>) -> Box<CTL> {
        match self {
            Connector::CAX => tail.ax(),
            Connector::NIL => tail,
            Connector::CEX => tail.ex(),
            Connector::_CAG => unimplemented!(),
        }
    }
}

enum WrapperOptions {
    None,
    NoParenMvar,
}

/// ALso array_exprs
fn is_metavar_or_arglist(prev_node: &Snode) -> bool {
    prev_node.is_metavar()
        || (prev_node.dot_data.is_dots() && dots_has_mv(&prev_node))
        || prev_node.has_kind(&SyntaxKind::ARG_LIST)
        || prev_node.has_kind(&SyntaxKind::PARAM_LIST)
        || prev_node.has_kind(&SyntaxKind::ARRAY_EXPR)
}

fn paren_matches(kind1: &SyntaxKind, kind2: &SyntaxKind) -> bool {
    let a1 = L_BROS.iter().find(|x| *x == kind1);
    let b1 = R_BROS.iter().find(|x| *x == kind2);

    if let (Some(a1), Some(b1)) = (a1, b1) {
        match (*a1, *b1) {
            (SyntaxKind::L_PAREN, SyntaxKind::R_PAREN) => return true,
            (SyntaxKind::L_ANGLE, SyntaxKind::R_ANGLE) => return true,
            (SyntaxKind::L_CURLY, SyntaxKind::R_CURLY) => return true,
            (SyntaxKind::L_BRACK, SyntaxKind::R_BRACK) => return true,
            _ => return false,
        }
    } else {
        return false;
    }
}

pub fn make_ctl_simple(snode: &Snode, _prev_is_mvar: bool, freevars: &Vec<(MetavarName, usize)>) -> CTL {
    fn get_kind_pred(ctl: Box<CTL>, kind: &Vec<SyntaxKind>, prev_is_mvar: bool) -> Box<CTL> {
        let kind_pred = Box::new(CTL::Pred(Predicate::Kind(kind.clone(), prev_is_mvar)));
        let fctl = CTL::And(Strict::Strict, kind_pred, ctl.ax());
        Box::new(fctl)
    }

    fn handle_dots(
        dots: &Snode,
        attach_end: Option<Box<CTL>>,
        pim: bool,
        ln: &mut usize,
        freevars: &Vec<(MetavarName, usize)>,
    ) -> Box<CTL> {
        // The parent_kinds is not required for dots children
        // So it is okay to set any value
        // dprintln!("{}", dots.getstring());
        assert_eq!(dots.children.len(), 2, "[INTERNAL ERROR] Dots have not been processed or grouped properly. Check pnode and mnode assimilation code.");

        let kinds1 = &dots.children[0].kinds()[0];
        let kinds2 = &dots.children[1].kinds()[0];
        if paren_matches(kinds1, kinds2) {
            let a2 = aux!(&dots.children[1], attach_end, false, ln, freevars, FAST_TRACK); // Fast track because we need to use the afternodeedge
            let tmp = Box::new(CTL::Pred(Predicate::AfterNode(dots.wrapper.is_modded))).and(a2.ax()); // After & AX(})
            let tmp = Box::new(CTL::Exists(true, MetavarName::create_v(), tmp));
            let tmp = tmp.ex();
            // Ex (After & AX (}))
            // // eprintln!("ln - {}", ln);
            let a1 = aux!(&dots.children[0], None, pim, ln, freevars);
            // // eprintln!("ln2 - {}", ln);
            let a1 = a1.and(tmp);
            return Box::new(CTL::Exists(
                false,
                MetavarName::new(format!("l{}", (*ln + 1))),
                a1,
            ));
        }

        //This is just for
        //Everything in the comments assume a...b

        //a
        let s1 = &dots.children[0];
        //b
        let s2 = &dots.children[1];

        let mut tmps1 = s1.clone();
        tmps1.remove_all_mods();

        let mut tmps2 = s2.clone();
        tmps2.remove_all_mods();

        if s2.dot_data.is_dots() {
            let b2 = handle_dots(s2, attach_end, pim, ln, freevars);
            //a for !(a V b)
            let mut a1 = aux!(&tmps1, None, false, &mut (ln.clone()), freevars);
            let mut b1 = aux!(&tmps2.children[0], None, false, &mut (ln.clone()), freevars);
            let mut f = |ctl: &mut CTL| match ctl {
                CTL::Pred(p) => p.set_unmodif(),
                CTL::Exists(_keep, _, _) => {}
                _ => {}
            };

            //removes any mods from a and b in
            // !(a v b)
            CTL::do_ctl(&mut a1, &mut f);
            CTL::do_ctl(&mut b1, &mut f);

            //creates the !(a v b)
            let tmp1 = Box::new(if dots.wrapper.is_modded {
                let tt = Box::new(CTL::Not(a1.or(b1)));
                let tt2 = Box::new(CTL::Exists(
                    true,
                    MetavarName::create_v(),
                    // this is the end of the line i wanna li
                    Box::new(CTL::Pred(Predicate::Token(true))),
                ));
                CTL::And(Strict::Strict, tt, tt2)
            } else {
                CTL::Not(a1.or(b1))
            });

            let tmp2 = CTL::AU(Direction::Forward, Strict::Strict, tmp1, b2);

            return aux!(&dots.children[0], Some(Box::new(tmp2)), pim, ln, freevars);
        } else {
            //b for !(a V b)
            let mut b1 = aux!(&tmps2, None, false, &mut (ln.clone()), freevars);
            //b for A[!(...) U b]
            let b2 = aux!(s2, attach_end, false, ln, freevars);
            let mut a1 = aux!(&tmps1, None, false, &mut (ln.clone()), freevars);

            let mut f = |ctl: &mut CTL| match ctl {
                CTL::Pred(p) => p.set_unmodif(),
                CTL::Exists(_keep, _, _) => {}
                _ => {}
            };

            //removes any mods from a and b in
            // !(a v b)
            CTL::do_ctl(&mut b1, &mut f);
            CTL::do_ctl(&mut a1, &mut f);

            //creates the !(a v b)
            let tmp1 = Box::new(if dots.wrapper.is_modded {
                let tt = Box::new(CTL::Not(a1.or(b1)));
                let tt2 = Box::new(CTL::Exists(
                    true,
                    MetavarName::create_v(),
                    // this is the end of the line i wanna li
                    Box::new(CTL::Pred(Predicate::Token(true))),
                ));
                CTL::And(Strict::Strict, tt, tt2)
            } else {
                CTL::Not(a1.or(b1))
            });

            //makes the A[U]
            let tmp2 = CTL::AU(Direction::Forward, Strict::Strict, tmp1, b2);
            aux!(&dots.children[0], Some(Box::new(tmp2)), pim, ln, freevars)
        }
    }

    fn set_pm_true(ctl: &mut Box<CTL>) {
        match ctl.as_mut() {
            GenericCtl::False => {}
            GenericCtl::True => {}
            GenericCtl::Pred(p) => p.set_pm_true(),
            GenericCtl::Not(ctl) => set_pm_true(ctl),
            GenericCtl::Exists(_, _, ctl) => set_pm_true(ctl),
            GenericCtl::And(_, ctl, _) => set_pm_true(ctl),
            GenericCtl::AndAny(_, _, ctl, _) => set_pm_true(ctl),
            GenericCtl::HackForStmt(_, _, _, _) => todo!(),
            GenericCtl::Or(ctl, _) => set_pm_true(ctl),
            GenericCtl::Implies(ctl, _) => set_pm_true(ctl),
            GenericCtl::AF(_, _, ctl) => set_pm_true(ctl),
            GenericCtl::AX(_, _, ctl) => set_pm_true(ctl),
            GenericCtl::AG(_, _, ctl) => set_pm_true(ctl),
            GenericCtl::AW(_, _, ctl, _) => set_pm_true(ctl),
            GenericCtl::AU(_, _, ctl, _) => set_pm_true(ctl),
            GenericCtl::EF(_, ctl) => set_pm_true(ctl),
            GenericCtl::EX(_, ctl) => set_pm_true(ctl),
            GenericCtl::EG(_, ctl) => set_pm_true(ctl),
            GenericCtl::EU(_, ctl, _) => set_pm_true(ctl),
            GenericCtl::Let(_, _, _) => todo!(),
            GenericCtl::LetR(_, _, _, _) => todo!(),
            GenericCtl::Ref(_) => todo!(),
            GenericCtl::SeqOr(_, _) => todo!(),
            GenericCtl::Uncheck(_) => todo!(),
            GenericCtl::InnerAnd(ctl) => set_pm_true(ctl),
            GenericCtl::XX(_, _) => todo!(),
        }
    }

    fn node_pred(snode: &Snode, pm: bool, is_fast_track: bool) -> Box<CTL> {
        let modif = if snode.wrapper.is_modded {
            Modif::Modif
        } else {
            Modif::Unmodif
        };
        let p = Box::new(CTL::Pred(Predicate::Match(
            snode.clone(),
            modif,
            pm,
            is_fast_track,
        )));
        if snode.wrapper.is_modded {
            Box::new(CTL::Exists(true, MetavarName::create_v(), p))
        } else {
            p
        }
    }

    fn add_brace_label(
        mut ctl: Box<CTL>,
        snode: &Snode,
        ln: &mut usize,
        options: WrapperOptions,
    ) -> Box<CTL> {
        if matches!(options, WrapperOptions::NoParenMvar) {
            return ctl;
        }
        if let Some(kind) = snode.kinds().last() {
            if L_BROS.contains(kind) {
                let name = format!("l{}", *ln);
                *ln -= 1;
                ctl = ctl.add_paren(name);
            } else if R_BROS.contains(kind) {
                *ln += 1;
                let name = format!("l{}", *ln);
                ctl = ctl.add_paren(name);
            }
        }
        ctl
    }

    fn get_existentials(
        mut ret: Vec<(bool, MetavarName)>,
        ctl: Box<GenericCtl<Predicate, MetavarName, Vec<String>>>,
    ) -> (
        Vec<(bool, MetavarName)>,
        Box<GenericCtl<Predicate, MetavarName, Vec<String>>>,
    ) {
        match *ctl {
            CTL::Exists(keep, metavvar, d) => {
                ret.push((keep, metavvar));
                return get_existentials(ret, d);
            }
            CTL::And(_, _, _) => {
                return (ret, ctl);
            }
            _ => panic!("Should not be this CTL"),
        }
    }

    fn aux(
        snode: &Snode,
        attach_end: Option<Box<CTL>>,
        prev_is_mvar: bool,
        ln: &mut usize,
        freevars: &Vec<(MetavarName, usize)>,
        //optional args
        connector: Connector,
        options: WrapperOptions,
        is_fast_track: bool,
    ) -> Box<CTL> {
        //ignore comments
        // if snode.has_kind(&SyntaxKind::COMMENT) && !snode.is_dots {
        //     return Box::new(CTL::True)
        // }

        let mut nextctl = if snode.is_fake_branch() {
            // A fake node is a as a wrapper for a disjunction branch

            if snode.children.len() == 0 {
                // this is for when there is only one minus statement
                // in which case the plus tree will have no
                return Box::new(CTL::True);
            }

            // A disjunction branch should not be empty
            let mut rev_iter = snode.children.iter().rev().peekable();
            let mut snode = rev_iter.next().unwrap();
            if rev_iter.peek().is_none() {
                return aux!(
                    snode,
                    attach_end,
                    prev_is_mvar,
                    ln,
                    freevars,
                    connector,
                    WrapperOptions::None
                );
            }

            let prev_node = rev_iter.peek().unwrap();

            //Except at the top and bottom of the file
            //All comments are preceded and succeeded by other nodes
            //on the same level. I know it sounds weird.

            let mut spb = is_metavar_or_arglist(prev_node);
            let mut ctl = aux!(
                snode,
                attach_end,
                spb,
                ln,
                freevars,
                connector,
                WrapperOptions::None
            );
            // let mut spb: bool;

            while rev_iter.len() != 0 {
                // let p = CTL::AX(Direction::Forward, Strict::Strict, ctl);
                // ctl = Box::new(CTL::And(Strict::Strict, aux(snode), Box::new(p)));

                snode = rev_iter.next().unwrap();
                spb = rev_iter.peek().map_or(false, |x| is_metavar_or_arglist(x));
                ctl = aux!(snode, Some(ctl), spb, ln, freevars);
            }

            return ctl;
        } else if snode.children.is_empty() || snode.is_metavar() || snode.dot_data.is_dots() {
            //exprlist is special because it
            if !snode.dot_data.is_dots() {
                // ------------- CODE TO HANDLE SINGLE SNODES -------------------
                // Sets the modif
                let mut head = node_pred(snode, prev_is_mvar, is_fast_track);
                head = add_brace_label(head, snode, ln, options);
                //propagates
                let nextctl = if let Some(attach_end) = attach_end {
                    //If the node is one of { ( [ <
                    if snode.kinds().iter().any(|x| L_BROS.contains(x)) {
                        //if there is a { then there also exists an AfterNode
                        //this also adds the OR AfterNode condition for all
                        //left braces
                        // let connector =
                        //     connector.apply(attach_end.or(Box::new(CTL::Pred(Predicate::AfterNode(false)))));

                        let connector = connector.apply(attach_end);

                        let nextctl = head.and(connector);

                        Box::new(CTL::Exists(
                            false,
                            MetavarName::new(format!("l{}", *ln + 1)),
                            nextctl,
                        ))
                    } else {
                        let connector = connector.apply(attach_end);

                        let nextctl = head.and(connector);
                        nextctl
                    }
                } else {
                    head
                };

                nextctl
            } else {
                let dots = handle_dots(snode, attach_end, prev_is_mvar, ln, freevars);
                // dprintln!("{}", dots);
                dots
            }
        } else if snode.is_disj {
            let clen = snode.children.len();
            let mut tmp_len = *ln;
            let mut ctl = aux!(
                &snode.children[clen - 1],
                attach_end.clone(),
                prev_is_mvar,
                &mut tmp_len,
                freevars
            );
            if tmp_len != *ln {
                eprintln!("[Internal Error] Disjunction Parenthesis are not well balanced.");
            }
            for branch in &snode.children[0..clen - 1] {
                tmp_len = *ln;
                let b = aux!(&branch, attach_end.clone(), prev_is_mvar, &mut tmp_len, freevars);
                if tmp_len != *ln {
                    eprintln!("[Internal Error] Disjunction Parenthesis are not well balanced.");
                }
                ctl = ctl.or(b);
            }

            ctl
        } else if snode.is_unanchored() {
            panic!("Under development")
        } else if snode.children.len() == 1 {
            // // eprintln!("{:?}:{:?}", snode.children, snode.children[0].kinds());

            // No specific checks like for IF ann Binexpr have been put here
            // because only artifical nodes like fake can be single children
            let ctl = aux!(&snode.children[0], attach_end, false, ln, freevars);
            get_kind_pred(ctl, snode.kinds(), prev_is_mvar)
        } else if snode.has_kind(&SyntaxKind::IF_EXPR) {
            let parent_kinds = snode.kinds();
            let mut rev_iter = snode.children.iter().rev().peekable();
            // currently the next_node is the else branch or truebranch
            let mut next_node = rev_iter.next().unwrap();
            let else_kw = rev_iter.peek().unwrap();

            let ifexprctl = if else_kw.has_kind(&SyntaxKind::ELSE_KW) {
                //has else part
                let mut spb = is_metavar_or_arglist(else_kw);
                let falsebranch_ctl = aux!(next_node, attach_end.clone(), spb, ln, freevars);
                // ^ this is the falsebranch

                let else_kw_node = rev_iter.next().unwrap();
                // ^ else keyword
                // spb = rev_iter.peek().map_or(false, |x| is_metavar_or_arglist(x));

                next_node = rev_iter.next().unwrap();
                // ^ true block

                // ^ this ctl is the else branch
                let mut ctl: Box<CTL>;

                // Storing this because for letexprs need to modify spb
                let trueblock = next_node;
                spb = rev_iter.peek().map_or(false, |x| is_metavar_or_arglist(x));

                // This part is for if let Some(_) constructs only
                if !spb && rev_iter.peek().is_some() {
                    let next_node = rev_iter.peek().unwrap();
                    // For if let statements if in the Some(_) = cond1, and cond1 is a meta var then the true block has to
                    // be explicitly given the prev_is_metavar, because it it not in the same level as the mvar
                    if next_node.has_kind(&SyntaxKind::LET_EXPR) {
                        // Let expr will always have children
                        spb = is_metavar_or_arglist(next_node.children.last().unwrap());
                    }
                }

                let falsebranch_plus_elsekw = aux!(else_kw_node, Some(falsebranch_ctl), spb, ln, freevars);

                let truebranch = aux!(trueblock, attach_end, spb, ln, freevars);
                // ^ true block

                let suffix = truebranch.ex().and(falsebranch_plus_elsekw.ex());

                next_node = rev_iter.next().unwrap();
                // ^ condition snode

                spb = rev_iter.peek().map_or(false, |x| is_metavar_or_arglist(x));
                ctl = aux!(
                    next_node,
                    Some(suffix),
                    spb,
                    ln,
                    freevars,
                    Connector::NIL,
                    WrapperOptions::None
                );
                // ^ condition

                next_node = rev_iter.next().unwrap();
                spb = rev_iter.peek().map_or(false, |x| is_metavar_or_arglist(x));
                ctl = aux!(next_node, Some(ctl), spb, ln, freevars);
                // ^ if keyword

                while rev_iter.len() != 0 {
                    //takes care of the attributes
                    // let p = CTL::AX(Direction::Forward, Strict::Strict, ctl);
                    // ctl = Box::new(CTL::And(Strict::Strict, aux(snode), Box::new(p)));

                    next_node = rev_iter.next().unwrap();
                    spb = rev_iter.peek().map_or(false, |x| is_metavar_or_arglist(x));
                    ctl = aux!(next_node, Some(ctl), spb, ln, freevars);
                }

                ctl
            } else {
                //no else part
                let mut spb = is_metavar_or_arglist(else_kw); //elsekw here is the condition

                // This part is for if let Some(_) constructs only
                if !spb && rev_iter.peek().is_some() {
                    let next_node = rev_iter.peek().unwrap();
                    // For if let statements if in the Some(_) = cond1, and cond1 is a meta var then the true block has to
                    // be explicitly given the prev_is_metavar, because it it not in the same level as the mvar
                    if next_node.has_kind(&SyntaxKind::LET_EXPR) {
                        // Let expr will always have children
                        spb = is_metavar_or_arglist(next_node.children.last().unwrap());
                    }
                }

                //next_node is the truebranch
                let mut ctl = aux!(next_node, attach_end.clone(), spb, ln, freevars);

                next_node = rev_iter.next().unwrap();
                // ^ condition
                spb = is_metavar_or_arglist(next_node);

                // To compensate for the cfg branching off from condition
                let true_condition = if let Some(attach_end_unwrapped) = attach_end {
                    let suffix = attach_end_unwrapped.ex().and(ctl.ex());
                    aux!(
                        next_node,
                        Some(suffix),
                        spb,
                        ln,
                        freevars,
                        Connector::NIL,
                        WrapperOptions::None
                    )
                } else {
                    aux!(
                        next_node,
                        Some(ctl),
                        spb,
                        ln,
                        freevars,
                        Connector::CEX,
                        WrapperOptions::None
                    )
                };

                //if kw
                next_node = rev_iter.next().unwrap();
                spb = rev_iter.peek().map_or(false, |x| is_metavar_or_arglist(x));
                ctl = aux!(next_node, Some(true_condition), spb, ln, freevars);
                // ^ if keyword

                while rev_iter.len() != 0 {
                    //takes care of the attributes
                    // let p = CTL::AX(Direction::Forward, Strict::Strict, ctl);
                    // ctl = Box::new(CTL::And(Strict::Strict, aux(snode), Box::new(p)));

                    next_node = rev_iter.next().unwrap();
                    spb = rev_iter.peek().map_or(false, |x| is_metavar_or_arglist(x));
                    ctl = aux!(next_node, Some(ctl), spb, ln, freevars);
                }
                ctl
            };

            get_kind_pred(ifexprctl, parent_kinds, prev_is_mvar)
        } else if (snode.has_kind(&SyntaxKind::ARG_LIST)
            || snode.has_kind(&SyntaxKind::PARAM_LIST)
            || snode.has_kind(&SyntaxKind::ARRAY_EXPR))
            && snode
                .children
                .iter()
                .any(|x| x.is_comma_dots() || x.is_mvar_exprlist())
        {
            // basically checks for if a ..., is present

            // Since ArgList is treated as a single ctl term in our code
            // pim should not matter because it has no children
            let mut expr_lists_to_ex = vec![];
            let mut arglist = vec![];
            let mut curr_ctl: Option<Box<CTL>> = None;
            let mut curr_argslen = 0;
            let mut skip_comma_child = false;
            let mut modded: bool = false;

            expr_lists_to_ex.extend(freevars.iter().filter_map(|(mvar, index)| {
                if *index == snode.wrapper.index {
                    Some(mvar.clone())
                } else {
                    None
                }
            }));

            for i in (0..snode.children.len()).rev() {
                let arg = &snode.children[i];

                if arg.has_kind(&SyntaxKind::COMMA) && skip_comma_child {
                    skip_comma_child = false;
                    continue;
                }

                let prev_child = if i < (snode.children.len() - 1) {
                    Some(&snode.children[i + 1])
                } else {
                    None
                };
                if arg.is_comma_dots() {
                    if prev_child.is_some_and(|x| x.is_mvar_exprlist() || x.is_comma_dots()) {
                        panic!("CommaDots(...,) and Expression Lists cannot be side by side");
                    }

                    // Pushed accumulated ctl
                    if let Some(ctl) = curr_ctl {
                        arglist.push(ArgListElem::Arg(ctl, curr_argslen));
                        curr_argslen = 0;
                    }

                    curr_ctl = None;
                    modded |= arg.wrapper.is_modded;
                    arglist.push(ArgListElem::DotPresent(arg.wrapper.is_modded));
                } else if arg.is_mvar_exprlist() {
                    if prev_child.is_some_and(|x| x.is_mvar_exprlist() || x.is_comma_dots()) {
                        panic!("CommaDots(...,) and Expression Lists cannot be side by side");
                    }

                    // Pushed accumulated ctl
                    if let Some(ctl) = curr_ctl {
                        // By priority the right comma is skipped
                        if prev_child.is_some_and(|x| x.has_kind(&SyntaxKind::COMMA)) {
                            // removing the comma
                            // This should make the comma be absorbed by the exrplist
                            let no_comma = match *ctl {
                                CTL::And(_, _comma, rest) => match *rest {
                                    CTL::AX(_, _, rest) => rest,
                                    _ => {
                                        dprintln!("Should not be anything other than AX in this case.");
                                        panic!();
                                    }
                                },
                                _ => {
                                    dprintln!("Should not be anything other than And in this case.");
                                    panic!();
                                }
                            };
                            arglist.push(ArgListElem::Arg(no_comma, curr_argslen - 1));
                            curr_argslen = 0;
                        } else if i > 0 && *(&snode.children[i - 1].has_kind(&SyntaxKind::COMMA)) {
                            // If there is no comma on the right side but we still need to consume one comma
                            skip_comma_child = true;
                            arglist.push(ArgListElem::Arg(ctl, curr_argslen));
                            curr_argslen = 0;
                        } else {
                            arglist.push(ArgListElem::Arg(ctl, curr_argslen));
                            curr_argslen = 0;
                        }
                    }

                    curr_ctl = None;
                    // let mvarname = arg.wrapper.metavar.getminfo().0.clone();
                    arglist.push(ArgListElem::ExprLisrMvar(arg.clone()));

                    // This part is commented out because the metavar is added automatically by the freevars

                    // if !expr_lists_to_ex.contains(&mvarname) {
                    //     expr_lists_to_ex.push(mvarname)
                    // };

                    if arg.wrapper.is_modded {
                        if !expr_lists_to_ex.contains(&MetavarName::create_v()) {
                            expr_lists_to_ex.push(MetavarName::create_v())
                        };
                    }
                } else {
                    curr_argslen += 1;
                    if i > 0 {
                        curr_ctl = Some(aux!(
                            arg,
                            curr_ctl,
                            is_metavar_or_arglist(&snode.children[i - 1]),
                            ln,
                            freevars
                        ));
                    } else {
                        arglist.push(ArgListElem::Arg(
                            aux!(arg, curr_ctl, false, ln, freevars),
                            curr_argslen,
                        ));
                        curr_argslen = 0;
                        curr_ctl = None;
                    }
                }
            }
            arglist.reverse();
            // eprintln!("{:?}", arglist);
            // panic!();

            let mut tmpp = Box::new(GenericCtl::Pred(Predicate::AstMatch(
                if snode.has_kind(&SyntaxKind::ARG_LIST) || snode.has_kind(&SyntaxKind::ARRAY_EXPR) {
                    AstType::Arglist(ArgList(arglist))
                } else {
                    AstType::ParamList(ArgList(arglist))
                },
                prev_is_mvar,
            )));

            for mvar in expr_lists_to_ex {
                tmpp = Box::new(CTL::Exists(true, mvar, tmpp));
            }
            if modded {
                tmpp = Box::new(CTL::Exists(true, MetavarName::create_v(), tmpp));
            }

            // let tmpp = CTL::Exists((), (), ())
            //propagates
            let nextctl = if let Some(mut attach_end) = attach_end {
                if is_metavar_or_arglist(snode) {
                    set_pm_true(&mut attach_end);
                }

                let connector = connector.apply(attach_end);
                let nextctl = tmpp.and(connector);
                nextctl
            } else {
                tmpp
            };

            nextctl
        } else if snode.has_kind(&SyntaxKind::BIN_EXPR) {
            let parent_kinds = snode.kinds();
            let mut rev_iter = snode.children.iter().rev().peekable();
            let mut snode = rev_iter.next().unwrap();
            let prev_node = rev_iter.peek().unwrap();

            let mut spb = is_metavar_or_arglist(prev_node);
            let mut ctl = aux!(
                snode,
                attach_end,
                spb,
                ln,
                freevars,
                connector,
                WrapperOptions::None
            );

            snode = rev_iter.next().unwrap();
            spb = rev_iter.peek().map_or(false, |x| is_metavar_or_arglist(x));
            ctl = aux!(
                snode,
                Some(ctl),
                spb,
                ln,
                freevars,
                Connector::CAX,
                WrapperOptions::NoParenMvar
            );
            //So that '<' or '>' are not classified as a paren

            snode = rev_iter.next().unwrap();
            spb = rev_iter.peek().map_or(false, |x| is_metavar_or_arglist(x));
            ctl = aux!(snode, Some(ctl), spb, ln, freevars);

            get_kind_pred(ctl, parent_kinds, prev_is_mvar)
        } else if snode.has_kind(&SyntaxKind::TOKEN_TREE) {
            // All matching inside a tokentree is verbose
            // hence no brackets are matched
            let parent_kinds = snode.kinds();
            let mut rev_iter = snode.children.iter().rev().peekable();
            let mut snode = rev_iter.next().unwrap();
            let prev_node = rev_iter.peek().unwrap();

            //Except at the top and bottom of the file
            //All comments are preceded and succeeded by other nodes
            //on the same level. I know it sounds weird.

            let mut spb = is_metavar_or_arglist(prev_node);
            let mut ctl = aux!(
                snode,
                attach_end,
                spb,
                ln,
                freevars,
                connector,
                WrapperOptions::NoParenMvar
            );
            // let mut spb: bool;

            while rev_iter.len() != 0 {
                // let p = CTL::AX(Direction::Forward, Strict::Strict, ctl);
                // ctl = Box::new(CTL::And(Strict::Strict, aux(snode), Box::new(p)));

                snode = rev_iter.next().unwrap();
                spb = rev_iter.peek().map_or(false, |x| is_metavar_or_arglist(x));
                ctl = aux!(
                    snode,
                    Some(ctl),
                    spb,
                    ln,
                    freevars,
                    Connector::CAX,
                    WrapperOptions::NoParenMvar
                );
            }
            get_kind_pred(ctl, parent_kinds, prev_is_mvar)
        } else {
            let parent_kinds = snode.kinds();
            let mut rev_iter = snode.children.iter().rev().peekable();
            let mut snode = rev_iter.next().unwrap();
            let prev_node = rev_iter.peek().unwrap();

            //Except at the top and bottom of the file
            //All comments are preceded and succeeded by other nodes
            //on the same level. I know it sounds weird.

            let mut spb = is_metavar_or_arglist(prev_node);
            let mut ctl = aux!(
                snode,
                attach_end,
                spb,
                ln,
                freevars,
                connector,
                WrapperOptions::None
            );
            // let mut spb: bool;

            while rev_iter.len() != 0 {
                // let p = CTL::AX(Direction::Forward, Strict::Strict, ctl);
                // ctl = Box::new(CTL::And(Strict::Strict, aux(snode), Box::new(p)));

                snode = rev_iter.next().unwrap();
                spb = rev_iter.peek().map_or(false, |x| is_metavar_or_arglist(x));
                ctl = aux!(snode, Some(ctl), spb, ln, freevars);
            }
            get_kind_pred(ctl, parent_kinds, prev_is_mvar)
        };

        let freevars = freevars
            .iter()
            .filter(|(_, y)| y == &snode.wrapper.index)
            .map(|(x, _)| x)
            .collect_vec();
        for mvar in freevars {
            nextctl = Box::new(CTL::Exists(true, mvar.clone(), nextctl));
        }
        nextctl
    }

    // // eprintln!("{}", snode.getstring());
    // snode.print_tree();
    let ctl = aux!(snode, None, false, &mut 0, freevars);
    // dprintln!("Test: {} {:?}", ctl, freevars);

    //for the metavariables at the very top[BlockExpr; StmtList] which has been removed prior to being sent here
    match *ctl {
        CTL::And(_, _, b) => match *b {
            CTL::AX(_, _, b) => {
                let mut tmp = b;
                for (mvar, freevar) in freevars {
                    // Adds the inherited variables at the top-level
                    // TODO: only add the inherited variables that are present
                    // in that rule
                    if freevar == &usize::MAX {
                        tmp = Box::new(CTL::Exists(true, mvar.clone(), tmp));
                    }
                }
                *tmp
            }
            _ => panic!("Should not be anything but an AX"),
        },
        ctl => {
            let (mvars, d) = get_existentials(vec![], Box::new(ctl));
            match *d {
                CTL::And(_, _, b) => match *b {
                    CTL::AX(_, _, b) => {
                        let mut tmp = b;
                        for (mvar, freevar) in freevars {
                            // Adds the inherited variables at the top-level
                            // TODO: only add the inherited variables that are present
                            // in that rule
                            if freevar == &usize::MAX {
                                tmp = Box::new(CTL::Exists(true, mvar.clone(), tmp));
                            }
                        }
                        for (keep, mvar) in mvars {
                            tmp = Box::new(CTL::Exists(keep, mvar, tmp))
                        }
                        return *tmp;
                    }
                    _ => panic!("Should not be anything but an AX"),
                },
                _ => panic!("Should not be as of now, other than AND"),
            }
        } // CTL::Exists(k, mvar, d) => match *d {
          //     CTL::And(_, _, b) => match *b {
          //         CTL::AX(_, _, b) => {
          //             let mut tmp = b;
          //             for (mvar, freevar) in freevars {
          //                 // Adds the inherited variables at the top-level
          //                 // TODO: only add the inherited variables that are present
          //                 // in that rule
          //                 if freevar == &usize::MAX {
          //                     tmp = Box::new(CTL::Exists(true, mvar.clone(), tmp));
          //                 }
          //             }
          //             dprintln!("{:?} {}", mvar, tmp);
          //             CTL::Exists(k, mvar, tmp)
          //         }
          //         _ => panic!("Should not be anything but an AX"),
          //     },
          //     _ => panic!("Should not be as of now, other than AND"),
          // },
          // _ => panic!("Should not be as of now, other than AND"),
    }
    // *ctl
}
