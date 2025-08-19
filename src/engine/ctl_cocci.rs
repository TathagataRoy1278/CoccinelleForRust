use std::collections::LinkedList;
use std::fmt::Debug;
use std::fmt::Display;
use std::hash::Hash;
use std::rc::Rc;

use itertools::Itertools;
use ra_parser::SyntaxKind;

use crate::commons::ograph_extended::EdgeType;
use crate::commons::ograph_extended::{self, NodeIndex};
use crate::ctl::ctl_ast::{GenericCtl, GenericSubst, Modif};
use crate::ctl::ctl_engine::{self, Graph, Pred, Subs, TripleList, WitnessTree, CTL_ENGINE};
use crate::ctl::wrapper_ctl::WrappedBinding;
use crate::engine::cocci_vs_rs::match_nodes;
use crate::engine::cocci_vs_rs::Environment;
use crate::parsing_cocci::ast0::{MetavarName, Snode};
use crate::parsing_rs::ast_rs::Rnode;
use crate::parsing_rs::control_flow::Rflow;

use super::cocci_vs_rs::{MetavarBinding, Modifiers};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArgListElem {
    DotPresent,
    Arg(
        Box<
            GenericCtl<
                <Predicate as Pred>::ty,
                <Rc<GenericSubst<MetavarName, BoundValue>> as Subs>::Mvar,
                Vec<String>,
            >,
        >,
    ),
}

impl Debug for ArgListElem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DotPresent => write!(f, "CommaDots"),
            Self::Arg(arg0) => write!(f, "{}", arg0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArgList(pub Vec<ArgListElem>);

#[derive(Clone, PartialEq, Eq)]
pub enum BoundValue {
    Sub(Rc<Rnode>),
    Mod(Modifiers),
    Paren(usize),
    Label(usize),
    ValString(String),
}

type Substitution = crate::ctl::ctl_engine::Substitution<MetavarName, BoundValue>;

impl Debug for BoundValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sub(arg0) => write!(f, "{}", arg0),
            Self::Mod(arg1) => write!(f, "{:?}", arg1),
            Self::Label(l) => write!(f, "Label({})", l),
            Self::Paren(l) => write!(f, "Paren({})", l),
            Self::ValString(l) => write!(f, "{}", l),
        }
    }
}

impl Subs for Substitution {
    type Value = BoundValue;
    type Mvar = MetavarName;

    fn eq_val(_a: &Self::Value, _b: &Self::Value) -> bool {
        //shouldnt be required because Value implements equal
        todo!()
    }

    fn merge_val(a: &Self::Value, _b: &Self::Value) -> Self::Value {
        a.clone()
    }
}

type SubstitutionList = crate::ctl::ctl_engine::SubstitutionList<Substitution>;

#[derive(Clone)]
pub struct Node(NodeIndex, EdgeType);

impl Debug for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.1 {
            EdgeType::Default => write!(f, "{:?}D", self.0),
            EdgeType::NextSibling => write!(f, "{:?}NS", self.0),
            EdgeType::PrevSibling => write!(f, "{:?}PS", self.0),
            EdgeType::Sibling => write!(f, "{:?}S", self.0),
            EdgeType::Dummy => write!(f, "{:?}Du", self.0),
        }
    }
}

impl PartialEq for Node {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl PartialOrd for Node {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        match self.0.partial_cmp(&other.0) {
            Some(core::cmp::Ordering::Equal) => Some(core::cmp::Ordering::Equal),
            ord => return ord,
        }
    }
}

impl Ord for Node {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

impl Eq for Node {}

impl Hash for Node {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

impl<'a> Graph for Rflow<'a> {
    type Cfg = Rflow<'a>;

    //The EdgeType makes sure only those children are returned
    //which are connected with that edgetype, which is used later
    //when matching metavariables
    //Note that the use of the edgetype from predecessors_and_edges
    //gives us the type of edge that was traversed to get that node.
    //While both have the same data type (NodeIndex, EdgeType) the use
    //is different
    type Node = Node;

    fn predecessors(cfg: &Self::Cfg, node: &Self::Node) -> Vec<Self::Node> {
        let (node, tet) = (node.0, node.1);
        let preds = cfg.predecessors_and_edges(node);

        use EdgeType as Et;
        preds
            .into_iter()
            .filter_map(
                |(x, et)| {
                    //preds is all the predecessors of the current node.
                    //if pred is default and (the target edge is also default or is NextSibling)
                    match (et, tet) {
                        (Et::Default, Et::Default) | (Et::Default, Et::NextSibling) => {
                            Some(Node(x, Et::Default))
                        }
                        (Et::Default, Et::Sibling) | (Et::Default, Et::PrevSibling) => None,
                        (Et::Sibling, Et::Default) | (Et::Sibling, Et::NextSibling) => None,
                        (Et::Sibling, Et::Sibling) => Some(Node(x, Et::Sibling)),
                        (Et::Sibling, Et::PrevSibling) => Some(Node(x, Et::NextSibling)),
                        _ => panic!("ograph_extended should not use anything other than Default and Sibling"),
                    }
                }, //    if et == tet { Some(Node(x, EdgeType::Default)) } else { None }
            )
            .collect_vec()
    }

    fn successors(cfg: &Self::Cfg, node: &Self::Node) -> Vec<Self::Node> {
        let (node, tet) = (node.0, node.1);

        use EdgeType as Et;
        let succs = cfg.successors_and_edges(node);
        succs
            .into_iter()
            .filter_map(|(x, et)| match (et, tet) {
                (Et::Default, Et::Default) | (Et::Default, Et::PrevSibling) => Some(Node(x, Et::Default)),
                (Et::Default, Et::Sibling) | (Et::Default, Et::NextSibling) => None,
                (Et::Sibling, Et::Default) | (Et::Sibling, Et::PrevSibling) => None,
                (Et::Sibling, Et::Sibling) => Some(Node(x, Et::Sibling)),
                (Et::Sibling, Et::NextSibling) => Some(Node(x, Et::PrevSibling)),
                _ => {
                    panic!("ograph_extended should not use anything other than Default and Sibling")
                }
            })
            .collect_vec()
    }

    fn nodes(cfg: &Self::Cfg) -> Vec<Self::Node> {
        cfg.nodes()
            .into_iter()
            .map(|x| Node(x, EdgeType::Default))
            .collect_vec()
    }

    fn direct_predecessors(cfg: &Self::Cfg, node: &Self::Node) -> Vec<Self::Node> {
        <Rflow as Graph>::predecessors(cfg, node)
    }

    fn direct_successors(cfg: &Self::Cfg, node: &Self::Node) -> Vec<Self::Node> {
        <Rflow as Graph>::successors(cfg, node)
    }

    fn extract_is_loop(_cfg: &Self::Cfg, _node: &Self::Node) -> bool {
        return false;
        //TODO
    }

    fn size(cfg: &Self::Cfg) -> usize {
        cfg.nodes.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Predicate {
    Match(Snode, Modif, bool),
    //bool for if is after a metavariable
    //in which case successor is the next
    //sibling
    Kind(Vec<SyntaxKind>, bool),
    Paren(MetavarName, bool),
    Label(MetavarName, bool),
    //AfterNode is preceeded by { which
    //cannot beG::Node a metavar
    AfterNode,
    Token(bool), //bool means if token should be removed
    // ArgList(Modif, bool), // should be removed, pm
    AstMatch(ArgList, bool), //bool -> prev_is_mvar
}

impl Display for Predicate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Predicate::Match(node, modif, pm) => {
                let m = "";
                if *pm {
                    write!(f, "{}(M){} {}", node.getstring(), m, modif)
                } else {
                    write!(f, "{}{} {}", node.getstring(), m, modif)
                }
            }
            Predicate::Kind(kind, pm) => {
                if *pm {
                    write!(f, "{:?}(M) ", kind)
                } else {
                    write!(f, "{:?} ", kind)
                }
            }
            Predicate::Paren(mvar, _) => write!(f, "Paren({})", mvar),
            Predicate::Label(mvar, _) => write!(f, "Label({})", mvar),
            Predicate::AfterNode => write!(f, "After"),
            Predicate::Token(_) => write!(f, "Token"),
            Predicate::AstMatch(arglist, _) => arglist.fmt(f),
        }
    }
}

impl Predicate {
    // Have to be set before a metavar
    pub fn set_pm_true(&mut self) {
        match self {
            Predicate::Match(_, _, pm)
            | Predicate::Kind(_, pm)
            | Predicate::Paren(_, pm)
            | Predicate::Label(_, pm)
            | Predicate::AstMatch(_, pm) => *pm = true,
            Predicate::AfterNode => {}
            Predicate::Token(_) => {}
        }
    }

    pub fn set_unmodif(&mut self) {
        match self {
            Predicate::Match(_, modif, _)
                    // | Predicate::ArgList(modif, _)
                    => *modif = Modif::Unmodif,
            Predicate::Kind(_, _) => {}
            Predicate::Paren(_, _) => {}
            Predicate::Label(_, _) => {}
            Predicate::AfterNode => {}
            Predicate::Token(modi) => {
                        *modi = false;
                    }
            Predicate::AstMatch(_, _) => {},
        }
    }
}

pub enum MVar<'a> {
    NormalMatch(&'a Rnode),
}

impl Pred for Predicate {
    type ty = Predicate;
}

//Functions
fn create_subs(s: MetavarBinding) -> Substitution {
    match s.value {
        super::cocci_vs_rs::BindingValue::PyString(st) => {
            return Rc::new(GenericSubst::Subst(s.metavarinfo, BoundValue::ValString(st)))
        }
        super::cocci_vs_rs::BindingValue::Rnode(rnode) => {
            return Rc::new(GenericSubst::Subst(s.metavarinfo, BoundValue::Sub(rnode)))
        }
    }
}
fn _tokenf(_a: &Snode, _b: &Rnode) -> Vec<MetavarBinding> {
    vec![]
}

// pub fn match_arg_lists<'a>(snode: &Snode) -> TripleList<Rflow<'a>, Substitution, Predicate> {
//     let ret = LinkedList::new();

//     for child in snode.children[1..snode.children.len() - 1].iter() {
//         make_ctl_simple(child, false, freevars);
//     }

//     return ret;
// }tet
pub type CWitnessTree<'a> = WitnessTree<Rflow<'a>, Substitution, Predicate>;

/// Returns true if you can pick exactly one value from each sorted list in `b`
/// so that the picked values appear in order as a (not-necessarily-contiguous)
/// subsequence of the sorted array `a`.
///
/// Assumes `a` and every list in `b` are sorted non-decreasing
pub fn exists_sequence_linear(
    rnode_arglist: &[NodeIndex],
    ctl_arglist_matches: &[Vec<NodeIndex>],
) -> Option<Vec<NodeIndex>> {
    let n = rnode_arglist.len();
    let mut i = 0usize; // next index in `a` we can use
    let mut ret = vec![];

    // fn aux(a: &[NodeIndex], b: &[Vec<NodeIndex>], mut i: usize) -> Vec<Vec<NodeIndex>> {
    //     'next_list: for arg_matches in ctl_arglist_matches {
    //         if arg_matches.is_empty() {
    //             // Must choose one element per list, so an empty list makes it impossible.
    //             return None;
    //         }
    //         let mut j = i; // scan pointer in `a`
    //         let mut k = 0usize; // scan pointer in `choices`

    //         while j < n && k < arg_matches.len() {
    //             let rnode_arg_nodeindex = rnode_arglist[j];
    //             let ck = arg_matches[k];
    //             if rnode_arg_nodeindex.to_usize() == ck.to_usize() {
    //                 // lock this match; move `i` past it and go to the next list
    //                 ret.push(rnode_arg_nodeindex);
    //                 i = j + 1;
    //                 continue 'next_list;
    //             } else if rnode_arg_nodeindex.to_usize() < ck.to_usize() {
    //                 j += 1; // advance in `a`
    //             } else {
    //                 k += 1; // advance in `choices`
    //             }
    //         }
    //         // No value from `choices` appears at/after position `i` in `a`
    //         return None;
    //     }
    //     todo!()
    // }

    'next_list: for arg_matches in ctl_arglist_matches {
        if arg_matches.is_empty() {
            // Must choose one element per list, so an empty list makes it impossible.
            return None;
        }
        let mut j = i; // scan pointer in `a`
        let mut k = 0usize; // scan pointer in `choices`

        while j < n && k < arg_matches.len() {
            let aj = rnode_arglist[j];
            let ck = arg_matches[k];
            if aj.to_usize() == ck.to_usize() {
                // lock this match; move `i` past it and go to the next list
                ret.push(aj);
                i = j + 1;
                continue 'next_list;
            } else if aj.to_usize() < ck.to_usize() {
                j += 1; // advance in `a`
            } else {
                k += 1; // advance in `choices`
            }
        }
        // No value from `choices` appears at/after position `i` in `a`
        return None;
    }

    Some(ret)
}

fn is_arglist_match<'a>(
    graph: &<Rflow as Graph>::Cfg,
    node: NodeIndex,
    arglist_matches: &[Vec<NodeIndex>],
) -> Option<Vec<NodeIndex>> {
    let mut args = vec![];
    //ArgList should have only one direct child
    let mut node = <Rflow as Graph>::successors(graph, &Node(node, EdgeType::Default))
        .remove(0)
        .0;
    loop {
        eprintln!("Node - {:?} {:?}", node, graph.node(node).data().rnode());
        let mut nextarg: Vec<<Rflow as Graph>::Node> =
            <Rflow as Graph>::successors(graph, &Node(node, EdgeType::NextSibling));
        assert_eq!(
            nextarg.len(),
            1,
            "[Internal Error] An arg shouldnt have more than one sibling"
        );
        let arg = nextarg.remove(0);
        let rnode = graph
            .get_node(arg.0)
            .data()
            .rnode()
            .expect("Rnode should be present here");
        node = arg.0;

        args.push(arg.0);

        if rnode.has_kind(&SyntaxKind::R_PAREN) {
            break;
        }
    }

    return exists_sequence_linear(args.as_slice(), arglist_matches);
}

fn labels_for_ctl<'a>() -> fn(
    flow: &<Rflow<'a> as Graph>::Cfg,
    arglists: &[NodeIndex],
    &<Predicate as Pred>::ty,
    &Vec<&Environment>,
) -> LinkedList<
    Rc<(
        <Rflow<'a> as Graph>::Node,
        SubstitutionList,
        Vec<WitnessTree<Rflow<'a>, Substitution, Predicate>>,
    )>,
> {
    fn match_label<'a>(
        flow: &'a Rflow<'a>,
        rnode_arglists: &[NodeIndex],
        p: &<Predicate as Pred>::ty,
        inherited_bindings: &Vec<&Environment>,
    ) -> TripleList<Rflow<'a>, Substitution, Predicate> {
        match &p {
            Predicate::Match(snode, modif, pim) => {
                flow.nodes().iter().fold(LinkedList::new(), |mut prev, node| {
                    if flow.node(*node).data().is_dummy() {
                        prev
                    } else {
                        let rnode = flow.node(*node).data().rnode().unwrap();
                        let envs = match_nodes(snode, rnode, inherited_bindings);
                        for env in envs {
                            if !env.failed {
                                let mut t = vec![];
                                if modif.ismodif() {
                                    t.push(Rc::new(GenericSubst::Subst(
                                        MetavarName::create_v(),
                                        BoundValue::Mod(env.modifiers),
                                    )));
                                }
                                let bindings_exist = !env.bindings.is_empty();
                                t.extend(env.bindings.into_iter().map(|s| create_subs(s)).collect_vec());

                                let et = match (bindings_exist, pim) {
                                    // !t.isempty() is true if it is a metavar
                                    (true, false) => EdgeType::NextSibling,
                                    (false, false) => EdgeType::Default,
                                    (true, true) => EdgeType::Sibling,
                                    (false, true) => EdgeType::PrevSibling,
                                };

                                let sub = Rc::new((Node(node.clone(), et), t, vec![]));

                                prev.push_back(sub);
                            }
                        }
                        prev
                    }
                })
            }
            Predicate::Kind(kinds, pim) => {
                // // eprintln!("krodher agun {:?}", kind);
                flow.nodes().iter().fold(LinkedList::new(), |mut prev, node| {
                    if flow.node(*node).data().is_dummy() {
                        prev
                    } else {
                        if flow.node(*node).data().rnode().unwrap().kinds().ends_with(kinds) {
                            let tet = if *pim {
                                EdgeType::PrevSibling
                            } else {
                                EdgeType::Default
                            };
                            prev.push_back(Rc::new((Node(node.clone(), tet), vec![], vec![])))
                        }
                        prev
                    }
                })
            }
            Predicate::Paren(mvar, pim) => {
                flow.nodes().iter().fold(LinkedList::new(), |mut acc, nodei| {
                    if flow.node(*nodei).data().is_dummy() {
                        return acc;
                    }

                    let node = flow.node(*nodei);
                    let nodew = node.data();
                    let tet = if *pim {
                        EdgeType::PrevSibling
                    } else {
                        EdgeType::Default
                    };

                    // rnode can be unwrapped because not dummy
                    // kinds always has atleast one element so it can be unwrapped
                    // let kind = nodew.rnode().unwrap().kinds().last().unwrap();
                    if nodew.paren_val().is_some() {
                        let pval: BoundValue = BoundValue::Paren(nodew.paren_val().unwrap());
                        let sub = vec![Rc::new(GenericSubst::Subst(mvar.clone(), pval))];
                        acc.push_back(Rc::new((Node(nodei.clone(), tet), sub, vec![])));
                    };
                    acc
                })
            }
            Predicate::Label(mvar, pim) => flow.nodes().iter().fold(LinkedList::new(), |mut prev, node| {
                if flow.node(*node).data().is_dummy() {
                    return prev;
                }

                let binding = flow.node(*node);
                let nodew = binding.data();
                let tet = if *pim {
                    EdgeType::PrevSibling
                } else {
                    EdgeType::Default
                };
                let nodei = Node(node.clone(), tet);
                let label = nodew.label();
                let subs = Rc::new(GenericSubst::Subst(
                    mvar.clone(),
                    BoundValue::Label(label.unwrap()),
                ));
                prev.push_back(Rc::new((nodei, vec![subs], vec![])));
                prev
            }),
            Predicate::AfterNode => flow.nodes().iter().fold(LinkedList::new(), |mut prev, nodei| {
                match flow.node(*nodei).data() {
                    crate::parsing_rs::control_flow::Node::StartNode => {}
                    crate::parsing_rs::control_flow::Node::AfterNode => {
                        let node = Node(nodei.clone(), EdgeType::Default);
                        prev.push_back(Rc::new((node, vec![], vec![])));
                    }
                    crate::parsing_rs::control_flow::Node::RnodeW(_) => {}
                    crate::parsing_rs::control_flow::Node::EndNode => {}
                }
                prev
            }),
            Predicate::Token(modi) => {
                flow.nodes().iter().fold(LinkedList::new(), |mut acc, node| {
                    if flow.node(*node).data().is_dummy() {
                        return acc;
                    }

                    let binding = flow.node(*node);
                    let rnode = binding.data().rnode().unwrap();

                    if rnode.astnode.is_some() {
                        //is a token
                        let subs = if *modi {
                            vec![Rc::new(GenericSubst::Subst(
                                MetavarName::create_v(),
                                BoundValue::Mod(Modifiers {
                                    minuses: vec![(rnode.wrapper.info.charstart, rnode.wrapper.info.charend)],
                                    pluses: vec![],
                                }),
                            ))]
                        } else {
                            vec![]
                        };

                        acc.push_back(Rc::new((Node(node.clone(), EdgeType::Dummy), subs, vec![])));
                        return acc;
                    } else {
                        return acc;
                    }
                })
            }
            Predicate::AstMatch(arglist, pim) => {
                // As of now this only handles arglists with commas
                // match_arg_lists(snode)
                let mut rettriple: TripleList<Rflow<'a>, Substitution, Predicate> = LinkedList::new();

                eprintln!("arglsit {:?}", arglist);
                let mut matches_from_ctl_arglist = arglist
                    .0
                    .iter()
                    .filter_map(|x| match x {
                        ArgListElem::DotPresent => None,
                        ArgListElem::Arg(argctl) => Some(processctl(argctl, flow, inherited_bindings, true)),
                    })
                    .collect_vec();

                for arglist_nodeindex in rnode_arglists {
                    let mut tmp_triple = LinkedList::new();

                    matches_from_ctl_arglist.iter_mut().for_each(|arglist| {
                        arglist.iter().sorted_by_key(|x| x.0 .0);
                    });

                    // eprintln!("gmatches - {:?}", matches_from_ctl_arglist);
                    let matches = matches_from_ctl_arglist
                        .iter()
                        .map(|x| x.iter().map(|nodeindex| nodeindex.0 .0).collect_vec())
                        .collect_vec();
                    // eprintln!("gmatches - {:?}", matches);

                    if let Some(args) = is_arglist_match(flow, *arglist_nodeindex, matches.as_slice()) {
                        for (ind, arg_nodeindex) in args.iter().enumerate() {
                            let triple = (matches_from_ctl_arglist[ind]
                                .iter()
                                .find(|x| x.0 .0 == *arg_nodeindex))
                            .unwrap()
                            .clone();
                            if tmp_triple.is_empty() {
                                tmp_triple.push_back(triple);
                            } else {
                                let mut tmp = LinkedList::new();
                                tmp.push_back(triple);
                                eprintln!("mp_triple - {:?}", tmp_triple);
                                tmp_triple = CTL_ENGINE::<Rflow<'a>, Substitution, Predicate>::triples_conj(
                                    &tmp_triple,
                                    &tmp,
                                );
                                eprintln!("tmp_triple - {:?}", tmp_triple);
                            }
                        }

                        let triple = tmp_triple.pop_back().unwrap();

                        // Not sure the pim is necessary
                        let triple = Rc::new((
                            Node(
                                *arglist_nodeindex,
                                match pim {
                                    true => EdgeType::PrevSibling,
                                    false => EdgeType::Default,
                                },
                            ),
                            triple.1.clone(),
                            triple.2.clone(),
                        ));
                        // tmp_triple should always have one element
                        rettriple.push_back(triple);
                    }
                }
                return rettriple;
            }
        }
    }

    return match_label;

    // todo!()
}

// fn wrap_label(f: impl Fn(<Predicate as Pred>::ty) -> Vec<(usize, SubstitutionList)>) -> impl Fn(2) {
//
// }

type _WB<Val> = WrappedBinding<Val>;

// fn wrap_label(oldlabelfn: impl Fn(<Predicate as Pred>::ty) -> Vec<(usize, SubstitutionList)>) {
//     fn newlabelfn(p: <Predicate as Pred>::ty) {
//         let (p, predvar) = p;
//         let penv = |pp: <Predicate as Pred>::ty| match predvar {
//             Modif::Modif(x) => {
//                 vec![GenericSubst::Subst(x, WB::<Rc<Rnode>>::PredVal(Modif::Modif(pp)))]
//             }
//             Modif::Unmodif(x) => {
//                 vec![GenericSubst::Subst(x, WB::<Rc<Rnode>>::PredVal(Modif::Unmodif(pp)))]
//             }
//             Modif::Control => vec![],
//         };
//         fn conv_sub<Mvar: Clone + Eq, Val: Clone>(
//             sub: GenericSubst<Mvar, Val>,
//         ) -> GenericSubst<Mvar, WB<Val>> {
//             match sub {
//                 GenericSubst::Subst(x, v) => GenericSubst::Subst(x, WB::ClassicVal(v)),
//                 GenericSubst::NegSubst(x, v) => GenericSubst::NegSubst(x, WB::<Val>::ClassicVal(v)),
//             }
//         }
//         fn conv_trip<Mvar: Clone + Eq>(
//             s: (Predicate, Modif<MetavarName>),
//             pp: (Predicate, Modif<MetavarName>),
//             env: GenericSubstList<Mvar, (Predicate, Modif<MetavarName>)>,
//             penv: impl FnOnce(
//                 (Predicate, Modif<MetavarName>),
//             ) -> Vec<
//                 GenericSubst<
//                     MetavarName,
//                     WrappedBinding<(Predicate, Modif<MetavarName>), Rc<Rnode>>,
//                 >,
//             >,
//         ) -> (
//             (Predicate, Modif<MetavarName>),
//             Vec<
//                 GenericSubst<
//                     MetavarName,
//                     WrappedBinding<(Predicate, Modif<MetavarName>), Rc<Rnode>>,
//                 >,
//             >,
//             Vec<
//                 GenericSubst<
//                     Mvar,
//                     WrappedBinding<
//                         (Predicate, Modif<MetavarName>),
//                         (Predicate, Modif<MetavarName>),
//                     >,
//                 >,
//             >,
//             Vec<(Predicate, Modif<MetavarName>)>,
//         ) {
//             (s, penv(pp), env.into_iter().map(|x| conv_sub(x)).collect_vec(), vec![])
//         }
//     }

//     todo!();
// }

pub fn model_for_ctl<'a>(
    flow: &'a Rflow<'a>,
) -> (
    &'a <Rflow<'a> as Graph>::Cfg,
    fn(
        &<Rflow<'a> as Graph>::Cfg,
        &[NodeIndex],
        &<Predicate as Pred>::ty,
        &Vec<&Environment>,
    ) -> TripleList<Rflow<'a>, Substitution, Predicate>,
    // impl Fn(<Predicate as Pred>::ty) -> Vec<(<Rflow<'a> as Graph>::Node, SubstitutionList, Vec<WitnessTree<Rflow<'a>, Substitution, Predicate>>)> + 'a,
    fn(&<Predicate as Pred>::ty) -> bool,
    Vec<<ograph_extended::Graph<crate::parsing_rs::control_flow::Node<'a>> as ctl_engine::Graph>::Node>,
) {
    let nodes = flow
        .nodes()
        .into_iter()
        .map(|x| Node(x, EdgeType::Default))
        .collect_vec();
    fn f(_: &<Predicate as Pred>::ty) -> bool {
        true
    }
    (flow, labels_for_ctl(), f, nodes)
}

pub fn get_arglists<'a>(flow: &'a Rflow<'a>) -> Vec<NodeIndex> {
    return flow.nodes().iter().fold(vec![], |mut acc, i| {
        let node = flow.get_node(*i);
        match node.data().rnode() {
            Some(rnode) => {
                if rnode.has_kind(&SyntaxKind::ARG_LIST) {
                    acc.push(*i);
                }
            }
            _ => {}
        }

        acc
    });
}

pub fn processctl<'a>(
    ctl: &GenericCtl<
        <Predicate as Pred>::ty,
        <Rc<GenericSubst<MetavarName, BoundValue>> as Subs>::Mvar,
        Vec<String>,
    >,
    flow: &'a Rflow<'a>,
    inherited_bindings: &Vec<&Environment>,
    debug: bool,
) -> TripleList<Rflow<'a>, Substitution, Predicate> {
    // let inherited_bindings: Vec<Rc<GenericSubst<MetavarName, BoundValue>>> = inherited_bindings
    //     .iter()
    //     .map(|x| Rc::new(GenericSubst::Subst(x.metavarinfo, BoundValue::Sub(x.rnode))))
    //     .collect_vec();
    let arglists = get_arglists(flow);
    let mut engine = CTL_ENGINE::<Rflow<'a>, Substitution, Predicate>::new(
        flow,
        debug,
        inherited_bindings,
        arglists.as_slice(),
    );
    let model = &model_for_ctl(flow);
    let tmp = engine.sat(model, ctl, vec![]);
    return tmp;
}
