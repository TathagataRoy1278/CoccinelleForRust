use std::collections::LinkedList;
use std::fmt::Debug;
use std::fmt::Display;
use std::hash::Hash;
use std::rc::Rc;

use either::Either;
use itertools::Itertools;
use ra_parser::SyntaxKind;

use crate::commons::info::DebugInfo;
use crate::commons::info::R_BROS;
use crate::commons::ograph_extended::EdgeType;
use crate::commons::ograph_extended::{self, NodeIndex};
use crate::ctl::ctl_ast::GenericWitnessTree;
use crate::ctl::ctl_ast::{GenericCtl, GenericSubst, Modif};
use crate::ctl::ctl_engine::{self, Graph, Pred, Subs, TripleList, WitnessTree, CTL_ENGINE};
use crate::ctl::wrapper_ctl::WrappedBinding;
use crate::dprintln;
use crate::engine::cocci_vs_rs::match_nodes;
use crate::engine::cocci_vs_rs::BindingValue;
use crate::engine::cocci_vs_rs::Environment;
use crate::parsing_cocci::ast0::MetaVar;
use crate::parsing_cocci::ast0::{MetavarName, Snode};
use crate::parsing_rs::ast_rs::vec_rnode_eq;
use crate::parsing_rs::ast_rs::Rnode;
use crate::parsing_rs::control_flow::Rflow;

use super::cocci_vs_rs::{MetavarBinding, Modifiers};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArgListElem {
    ExprLisrMvar(Snode),
    DotPresent(bool),
    Arg(
        Box<
            GenericCtl<
                <Predicate as Pred>::ty,
                <Rc<GenericSubst<MetavarName, BoundValue>> as Subs>::Mvar,
                Vec<String>,
            >,
        >,
        usize, // for number of args represented by the ctl
    ),
}

impl Debug for ArgListElem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DotPresent(x) => write!(f, "CommaDots({})", x),
            Self::Arg(arg0, _) => write!(f, "{}", arg0),
            Self::ExprLisrMvar(mvar) => write!(f, "{:?}", mvar),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArgList(pub Vec<ArgListElem>);

#[derive(Clone, Eq)]
pub enum BoundValue {
    Sub(Rc<Rnode>),
    MultiSub(Vec<Rc<Rnode>>),
    Mod(Modifiers),
    Paren(usize),
    Label(usize),
    ValString(String),
}

impl PartialEq for BoundValue {
    fn eq(&self, other: &Self) -> bool {
        use BoundValue::*;
        match (self, other) {
            // multi sub is speacial
            (MultiSub(a), MultiSub(b)) => vec_rnode_eq(a, b),

            // --- everything else stays “normal” (structural, order-sensitive) ---
            (Sub(a), Sub(b)) => a == b,
            (Mod(a), Mod(b)) => a == b,
            (Paren(a), Paren(b)) => a == b,
            (Label(a), Label(b)) => a == b,
            (ValString(a), ValString(b)) => a == b,

            // different variants never equal
            _ => false,
        }
    }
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
            Self::MultiSub(vecofrnodes) => {
                write!(f, "{}", vecofrnodes.iter().map(|x| x.getstring()).join(" "))
            }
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
            EdgeType::AfterNodeEdge => write!(f, "{:?}AF", self.0),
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

    fn predecessors_unrestricted(cfg: &Self::Cfg, node: &Self::Node) -> Vec<Self::Node> {
        let (node, _) = (node.0, node.1);
        let preds = cfg.predecessors_and_edges(node);

        use EdgeType as Et;
        preds
            .into_iter()
            .map(
                |(x, _)| Node(x, Et::Default), //    if et == tet { Some(Node(x, EdgeType::Default)) } else { None }
            )
            .collect_vec()
    }

    fn successors_unrestricted(cfg: &Self::Cfg, node: &Self::Node) -> Vec<Self::Node> {
        let (node, _) = (node.0, node.1);
        let preds = cfg.successors_and_edges(node);

        use EdgeType as Et;
        preds
            .into_iter()
            .map(
                |(x, _)| Node(x, Et::Default), //    if et == tet { Some(Node(x, EdgeType::Default)) } else { None }
            )
            .collect_vec()
    }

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
                    // ET IS THE CONNECTION TO THE PREV NODE
                    match (et, tet) {
                        // Afternodeedge is surrounded by L/R Parens/Braces etc
                        (Et::AfterNodeEdge, Et::AfterNodeEdge) => Some(Node(x, Et::AfterNodeEdge)), // Not sure about Et::Default
                        (Et::AfterNodeEdge, _) => None,
                        (Et::Default, Et::AfterNodeEdge) | (Et::Sibling, Et::AfterNodeEdge) => None,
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
        // if let Some(_) = a.tst {

        // };

        use EdgeType as Et;
        let succs = cfg.successors_and_edges(node);
        succs
            .into_iter()
            .filter_map(|(x, et)| match (et, tet) {
                (Et::AfterNodeEdge, Et::AfterNodeEdge) => Some(Node(x, Et::AfterNodeEdge)),
                // (Et::AfterNodeEdge, Et::Default) => Some(Node(x, Et::AfterNodeEdge)),
                (Et::AfterNodeEdge, _) => None,
                (Et::Default, Et::AfterNodeEdge) | (Et::Sibling, Et::AfterNodeEdge) => None,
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
pub enum AstType {
    Arglist(ArgList),
    ParamList(ArgList),
}

impl AstType {
    pub fn get_arglist(&self) -> &ArgList {
        match self {
            Self::Arglist(arglist) => arglist,
            Self::ParamList(arglist) => arglist,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Predicate {
    Match(Snode, Modif, bool, bool),
    // bool for if is after a metavariable
    // in which case successor is the next
    // sibling
    // last bool for Match is for checking if
    // it is a fast track like { ... } for parens
    Kind(Vec<SyntaxKind>, bool),
    Paren(MetavarName, bool),
    Label(MetavarName, bool),
    //AfterNode is preceeded by { which
    //cannot beG::Node a metavar
    AfterNode(bool), //removed or not
    Token(bool),     //bool means if token should be removed
    // ArgList(Modif, bool), // should be removed, pm
    AstMatch(AstType, bool), //bool -> prev_is_mvar
}

impl Display for Predicate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Predicate::Match(node, modif, pm, _fast_track) => {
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
            Predicate::AfterNode(a) => write!(f, "After{}", if *a { "removed" } else { "" }),
            Predicate::Token(_) => write!(f, "Token"),
            Predicate::AstMatch(arglist, _) => arglist.fmt(f),
        }
    }
}

impl Predicate {
    // Have to be set before a metavar
    pub fn set_pm_true(&mut self) {
        match self {
            Predicate::Match(_, _, pm, _)
            | Predicate::Kind(_, pm)
            | Predicate::Paren(_, pm)
            | Predicate::Label(_, pm)
            | Predicate::AstMatch(_, pm) => *pm = true,
            Predicate::AfterNode(_) => {}
            Predicate::Token(_) => {}
        }
    }

    pub fn set_unmodif(&mut self) {
        match self {
            Predicate::Match(_, modif, _, _)
                    // | Predicate::ArgList(modif, _)
                    => *modif = Modif::Unmodif,
            Predicate::Kind(_, _) => {}
            Predicate::Paren(_, _) => {}
            Predicate::Label(_, _) => {}
            Predicate::AfterNode(a) => {*a = false;}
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
        super::cocci_vs_rs::BindingValue::VecRnode(rnodes) => {
            return Rc::new(GenericSubst::Subst(s.metavarinfo, BoundValue::MultiSub(rnodes)))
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

/// Returns all possible subsequences(not necessarily consecutive)
pub fn exists_sequence_linear(
    rnode_arglist: &[NodeIndex],
    ctl_arglist_matches: &[Vec<NodeIndex>],
) -> Option<Vec<Vec<NodeIndex>>> {
    fn aux(
        a: &[NodeIndex],
        b: &[Vec<NodeIndex>],
        rnode_arg_index: usize,
        ctl_match_index: usize,
        k: usize,
    ) -> Option<Vec<Vec<NodeIndex>>> {
        // eprintln!("===={} {} {}", rnode_arg_index, ctl_match_index, k);
        let arg_matches = &b[ctl_match_index];

        if arg_matches.is_empty() {
            // Must choose one element per list, so an empty list makes it impossible.
            return None;
        }
        let mut j = rnode_arg_index; // scan pointer in `a`
        let mut k = k; // scan pointer in `choices`

        let mut all = vec![];

        while j < a.len() && k < arg_matches.len() {
            let rnode_arg_nodeindex = a[j];
            let ck = arg_matches[k];
            // eprintln!(
            //     "===={} {} {} {:?} {:?}",
            //     rnode_arg_index, ctl_match_index, k, rnode_arg_nodeindex, ck
            // );
            if rnode_arg_nodeindex.to_usize() == ck.to_usize() {
                // lock this match; move `i` past it and go to the next list
                let curr_match = rnode_arg_nodeindex;

                // extends all with all the other values if curr_match did not match
                if k + 1 != arg_matches.len() {
                    //this one is not ? terminated because we already have one match
                    all.extend(aux(a, b, j, ctl_match_index, k + 1).unwrap_or(vec![]));
                }

                // here we have ? because we want to make sure that atleast one element from all the ctl_match_index s is presentif
                if (ctl_match_index + 1) != b.len() {
                    let mut rest = aux(a, b, j + 1, ctl_match_index + 1, 0)?;
                    rest.iter_mut().for_each(|x| x.insert(0, curr_match));
                    all.extend(rest);
                } else {
                    // if this is the last match
                    all.push(vec![curr_match]);
                };
                break;
            } else if rnode_arg_nodeindex.to_usize() < ck.to_usize() {
                j += 1; // advance in `a`
            } else {
                k += 1; // advance in `choices`
            }
        }

        // No value from `choices` appears at/after position `i` in `a`
        if all.is_empty() {
            return None;
        } else {
            Some(all)
        }
    }

    return aux(rnode_arglist, ctl_arglist_matches, 0, 0, 0);
}

fn is_arglist_match<'a>(
    graph: &<Rflow as Graph>::Cfg,
    arg_nodeindex: NodeIndex,
    arglist_matches: &[Vec<NodeIndex>],
) -> Option<Vec<Vec<NodeIndex>>> {
    let mut args = vec![];
    // ArgList should have only one direct child
    // node should be lparen

    //Should be first arg
    let mut node = <Rflow as Graph>::successors(graph, &Node(arg_nodeindex, EdgeType::Default))
        .remove(0)
        .0;
    args.push(node);
    loop {
        let mut next_rnode_arg: Vec<<Rflow as Graph>::Node> =
            <Rflow as Graph>::successors(graph, &Node(node, EdgeType::NextSibling));
        assert_eq!(
            next_rnode_arg.len(),
            1,
            "[Internal Error] An arg shouldnt have more than one sibling"
        );
        let arg = next_rnode_arg.remove(0);
        let rnode = graph
            .get_node(arg.0)
            .data()
            .rnode()
            .expect("Rnode should be present here");
        node = arg.0;

        args.push(arg.0);

        if R_BROS.iter().any(|r| rnode.has_kind(&r)) {
            break;
        }
    }

    // dprintln!("======{:?}, {:?}, {:?}", arg_nodeindex, args, arglist_matches);
    return exists_sequence_linear(args.as_slice(), arglist_matches);
    // panic!("{:?}", exists_sequence_linear(args.as_slice(), arglist_matches));
}

fn create_mods_and_subs_from_expr_list<'a>(
    flow: &'a Rflow<'a>,
    inherited_bindings: &Vec<&Environment>,
    mvar: &MetaVar,
    is_minus: bool,
    (mut start, mut len): (NodeIndex, usize),
    end: NodeIndex,
) -> (SubstitutionList, SubstitutionList) {
    let mvar_name = mvar.getminfo().0.clone();
    let mut bound_nodes = vec![];
    let mut minuses = vec![];

    //start always starts with a non-dummy node as it is an argument
    assert!(!flow.get_node(start).data().is_dummy());

    let start = {
        while len > 0 {
            let mut succs = flow.successors_with_edges(start, EdgeType::Sibling);
            if succs.len() > 1 {
                dprintln!("Arguments should have only one sibling node. Please report this error.");
            }

            start = succs.remove(0);
            len -= 1;
        }
        start
    };

    let mut curr = start;

    // if start node is already end then just exit
    while curr != end {
        assert!(!flow.get_node(curr).data().is_dummy());
        bound_nodes.push(Rc::new(flow.get_node(curr).data().rnode().unwrap().clone()));

        // Next node
        let mut succs = flow.successors_with_edges(curr, EdgeType::Sibling);
        if succs.len() > 1 {
            dprintln!("Arguments should have only one sibling node. Please report this error.");
        }

        curr = succs.remove(0);
    }

    if bound_nodes.first().is_some_and(|n| n.has_kind(&SyntaxKind::COMMA)) {
    bound_nodes.remove(0);
    }
    if bound_nodes.last().is_some_and(|n| n.has_kind(&SyntaxKind::COMMA)) {
        bound_nodes.pop();
    }

    if is_minus {
        let mut to_explore = vec![start];
        while !to_explore.is_empty() {
            let node = to_explore.pop().unwrap();

            if flow.get_node(node).data().is_dummy() || node == end {
                continue;
            }

            let rnode = flow
                .get_node(node)
                .data()
                .rnode()
                .expect("Already checked for dummy. Should not happen.");
            if rnode.children.len() == 0 {
                // gprintln!(
                //     "rnode {} {:?} {:?}",
                //     rnode.wrapper.index,
                //     rnode.getstring(),
                //     rnode.kinds()
                // );
                minuses.push(rnode.getpos());
            }

            to_explore.extend(flow.successors_with_edges(node, EdgeType::Default));
        }
    }

    let mods = if minuses.is_empty() {
        vec![]
    } else {
        vec![Rc::new(GenericSubst::Subst(
            MetavarName::create_v(),
            BoundValue::Mod(Modifiers {
                minuses: minuses,
                pluses: vec![],
            }),
        ))]
    };

    if mvar.isinherited() {
        let new_envs = inherited_bindings
            .iter()
            .filter(|env| {
                env.bindings.iter().any(|binding| {
                    binding.metavarinfo == mvar_name
                        && binding.value == BindingValue::VecRnode(bound_nodes.clone())
                })
            })
            .collect_vec();
        let subs = new_envs
            .into_iter()
            .flat_map(|env| {
                env.bindings
                    .iter()
                    .map(|binding| create_subs(binding.clone()))
                    .collect_vec()
            })
            .collect_vec();

        //No matches
        if subs.is_empty() {
            return (vec![], vec![]);
        } else {
            return (mods, subs);
        }
    } else {
        return (
            mods,
            vec![Rc::new(GenericSubst::Subst(
                mvar_name,
                BoundValue::MultiSub(bound_nodes),
            ))],
        );
    }
}

// flow is the whole cfg
// (start, len) is the last ctl geoup term and the number of snodes
// it covers sibling wise
// end is the start of the ctl where the thing must stop
fn generate_minuses<'a>(
    flow: &'a Rflow<'a>,
    (mut start, mut len): (NodeIndex, usize),
    end: NodeIndex,
) -> SubstitutionList {
    let mut minuses: Vec<(usize, usize)> = vec![];

    // gprintln!("Right - {:?}", start);
    // gprintln!("len - {}\nend- {:?}", len, end);
    //start always starts with a non-dummy node
    assert!(!flow.get_node(start).data().is_dummy());

    let start = {
        while len > 0 {
            let mut succs = flow.successors_with_edges(start, EdgeType::Sibling);
            if succs.len() > 1 {
                dprintln!("Arguments should have only one sibling node. Please report this error.");
            }

            start = succs.remove(0);
            len -= 1;
        }
        start
    };

    let mut to_explore = vec![start];
    while !to_explore.is_empty() {
        let node = to_explore.pop().unwrap();

        if flow.get_node(node).data().is_dummy() || node == end {
            continue;
        }

        let rnode = flow
            .get_node(node)
            .data()
            .rnode()
            .expect("Already checked for dummy. Should not happen.");
        if rnode.children.len() == 0 {
            // gprintln!(
            //     "rnode {} {:?} {:?}",
            //     rnode.wrapper.index,
            //     rnode.getstring(),
            //     rnode.kinds()
            // );
            minuses.push(rnode.getpos());
        }

        to_explore.extend(flow.successors_with_edges(node, EdgeType::Default));
    }

    return vec![Rc::new(GenericSubst::Subst(
        MetavarName::create_v(),
        BoundValue::Mod(Modifiers {
            minuses: minuses,
            pluses: vec![],
        }),
    ))];
}

fn labels_for_ctl<'a>() -> fn(
    flow: &<Rflow<'a> as Graph>::Cfg,
    arglists: &[NodeIndex],
    &<Predicate as Pred>::ty,
    &Vec<&Environment>,
    DebugInfo,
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
        debug: DebugInfo,
    ) -> TripleList<Rflow<'a>, Substitution, Predicate> {
        match &p {
            Predicate::Match(snode, modif, pim, is_fast_track) => {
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

                                let et = if *is_fast_track {
                                    EdgeType::AfterNodeEdge
                                } else {
                                    match (bindings_exist, pim) {
                                        // !t.isempty() is true if it is a metavar
                                        (true, false) => EdgeType::NextSibling,
                                        (false, false) => EdgeType::Default,
                                        (true, true) => EdgeType::Sibling,
                                        (false, true) => EdgeType::PrevSibling,
                                    }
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
                        let ckinds = flow.node(*node).data().rnode().unwrap().kinds();
                        if ckinds.ends_with(kinds)
                            || (kinds.contains(&SyntaxKind::ARG_LIST) // or condition because rnode still does not process macros properly
                                && ckinds.contains(&SyntaxKind::TOKEN_TREE))
                        // parse_rs gives up too early, so this is a hack.
                        //But it does not match things it shouldnt and will only work with empty brackets and (...)
                        {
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
            Predicate::AfterNode(removed) => {
                flow.nodes().iter().fold(LinkedList::new(), |mut prev, nodei| {
                    match flow.node(*nodei).data() {
                        crate::parsing_rs::control_flow::Node::StartNode => {}
                        crate::parsing_rs::control_flow::Node::AfterNode(parseinfo) => {
                            if !*removed {
                                let node = Node(nodei.clone(), EdgeType::AfterNodeEdge);
                                prev.push_back(Rc::new((node, vec![], vec![])));
                            } else {
                                let node = Node(nodei.clone(), EdgeType::AfterNodeEdge);
                                let mods: Substitution = Rc::new(GenericSubst::Subst(
                                    MetavarName::create_v(),
                                    BoundValue::Mod(Modifiers {
                                        minuses: vec![(parseinfo.charstart, parseinfo.charend)],
                                        pluses: vec![],
                                    }),
                                ));
                                prev.push_back(Rc::new((node, vec![mods], vec![])));
                            }
                        }
                        crate::parsing_rs::control_flow::Node::RnodeW(_) => {}
                        crate::parsing_rs::control_flow::Node::EndNode => {}
                    }
                    prev
                })
            }
            Predicate::Token(modi) => flow.nodes().iter().fold(LinkedList::new(), |mut acc, node| {
                if flow.node(*node).data().is_dummy() {
                    return acc;
                }

                let binding = flow.node(*node);
                let rnode = binding.data().rnode().unwrap();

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
            }),
            Predicate::AstMatch(asttype, pim) => {
                let arglist = asttype.get_arglist();
                let filter_kind = match asttype {
                    AstType::Arglist(_) => vec![SyntaxKind::ARG_LIST, SyntaxKind::ARRAY_EXPR],
                    AstType::ParamList(_) => vec![SyntaxKind::PARAM_LIST],
                };
                // As of now this only handles arglists with commas
                // match_arg_lists(snode)
                let mut rettriple: TripleList<Rflow<'a>, Substitution, Predicate> = LinkedList::new();

                // gprintln!("arglsit {:?}", arglist);
                let mut arg_mod_or_mvar_list = vec![];
                // let dot_mods = vec![];

                // Takes an arglist, separates all commadots, context and expr metavars.
                let matches_from_ctl_arglist = arglist
                    .0
                    .iter()
                    .filter_map(|x| match x {
                        ArgListElem::DotPresent(x) => {
                            arg_mod_or_mvar_list.push(Either::Left(*x));
                            None
                        }
                        ArgListElem::Arg(argctl, argslen) => Some((
                            processctl(argctl, flow, inherited_bindings, debug, false),
                            *argslen,
                        )),
                        ArgListElem::ExprLisrMvar(mvar) => {
                            arg_mod_or_mvar_list.push(Either::Right(mvar));
                            None
                        }
                    })
                    .collect_vec();

                let matches_from_ctl_arglist = matches_from_ctl_arglist
                    .into_iter()
                    .map(|(arglist, argslen)| {
                        (
                            arglist
                                .into_iter()
                                .sorted_by_key(|x| x.0 .0.clone())
                                .collect_vec(),
                            argslen,
                        )
                    })
                    .collect_vec();
                // dprintln!("matches - {:?}", matches_from_ctl_arglist);

                let matched_nodeindexes_for_all_args = matches_from_ctl_arglist
                    .iter()
                    .map(|(x, _)| x.iter().map(|nodeindex| nodeindex.0 .0).collect_vec())
                    .collect_vec();
                for rnode_arglist_nodeindex in rnode_arglists.iter().filter(|x| {
                    filter_kind
                        .iter()
                        .any(|kind| flow.get_node(**x).data().rnode().unwrap().has_kind(&kind))
                }) {
                    // eprintln!("gmatches - {:?}", rnode_arglist_nodeindex);
                    let mut ret_triples = vec![];

                    if let Some(rnode_matched_argslistlist) = is_arglist_match(
                        flow,
                        *rnode_arglist_nodeindex,
                        matched_nodeindexes_for_all_args.as_slice(),
                    ) {
                        // dprintln!("her {:?}", rnode_matched_argslistlist);
                        // These are the multiple matches for each rnode argument
                        // For example f(..., x, ...) matching f(1, 2, 3, 4, 5) would
                        // have a bunch of triples for the same function call
                        // So each of rnode_matched_arglist is a possible se of matches
                        // In the case about it could be [(, 1, )] or [(, 2, )] or ...
                        for rnode_matched_arglist in rnode_matched_argslistlist {
                            let mut triple_acc = None;
                            let mut last: Option<(NodeIndex, usize)> = None;
                            //Going through each of the arguments(non-commadots)
                            for (ind, arg_nodeindex) in rnode_matched_arglist.iter().enumerate() {
                                // eprintln!("{:?}", matches_from_ctl_arglist);
                                // eprintln!("{:?}", (ind, arg_nodeindex));
                                let mut curr_triple = (matches_from_ctl_arglist[ind]
                                    .0
                                    .iter()
                                    .find(|x| x.0 .0 == *arg_nodeindex))
                                .unwrap()
                                .clone();
                                let curr_nodeindex = curr_triple.0 .0;
                                let argslen = matches_from_ctl_arglist[ind].1;

                                // curr_nodeindex = Some(curr_triple.0 .0);
                                // This is just for comparision in triples_conj, it is later replaced by the proper edgetype
                                curr_triple = Rc::new((
                                    Node(*rnode_arglist_nodeindex, EdgeType::Default),
                                    curr_triple.1.clone(),
                                    curr_triple.2.clone(),
                                ));

                                if triple_acc.is_none() {
                                    // prev_nodeindex = curr_nodeindex;
                                    last = Some((curr_nodeindex, argslen));
                                    triple_acc = Some(curr_triple);
                                    // eprintln!("ump_triple - {:?}", triple_acc);
                                } else {
                                    // When in here argindex shuold always be more than 1
                                    assert!(ind > 0);
                                    let curr_argormod = arg_mod_or_mvar_list[ind - 1];
                                    let (minus_mods, subs) =
                                        if curr_argormod.is_left() && curr_argormod.unwrap_left() {
                                            (generate_minuses(flow, last.unwrap(), *arg_nodeindex), vec![])
                                        } else if curr_argormod.is_right() {
                                            let snode = curr_argormod.unwrap_right().clone();
                                            create_mods_and_subs_from_expr_list(
                                                flow,
                                                inherited_bindings,
                                                &snode.wrapper.metavar,
                                                snode.wrapper.mcodekind.is_minus(),
                                                last.unwrap(),
                                                *arg_nodeindex,
                                            )
                                        } else {
                                            (vec![], vec![])
                                        };
                                    // crate::dprintln!("{:?}", minus_mods);
                                    // Checks if the metavar returned any mathces
                                    // if not no triples will be returned

                                    if curr_argormod.is_right() && subs.is_empty() {
                                        triple_acc = None;
                                        break;
                                    }

                                    let mut new_subs = curr_triple.1.clone();
                                    new_subs.extend(subs);
                                    new_subs.sort_by_key(|x| x.mvar().clone());

                                    let new_curr_triple =
                                        Rc::new((curr_triple.0.clone(), new_subs, curr_triple.2.clone()));

                                    last = Some((curr_nodeindex, argslen));

                                    // Since triples_conj only takes linkedlists
                                    let mut tmp1 = LinkedList::new();
                                    tmp1.push_back(triple_acc.unwrap());

                                    let mut tmp2 = LinkedList::new();
                                    tmp2.push_back(new_curr_triple);

                                    let mut res =
                                        CTL_ENGINE::<Rflow<'a>, Substitution, Predicate>::triples_conj(
                                            &tmp1, &tmp2,
                                        );

                                    if res.len() > 1 {
                                        dprintln!("After conjunction of triples for the arguments in arglist there is more than one result. Should be 0 or 1.");
                                        triple_acc = Some(res.pop_back().unwrap());
                                    } else if res.len() == 0 {
                                        triple_acc = None;
                                        // No matches from here
                                        break;
                                    } else {
                                        let res = res.pop_back().unwrap();

                                        // This is for the binding of the the expression list
                                        // There should only be at most one expression list in between
                                        //two concrete ctl terms which represent arguments
                                        // let mut new_subs = res.1.clone();
                                        // if !subs.is_empty() {
                                        //     assert_eq!(subs.len(), 1);
                                        //     new_subs.extend(subs);
                                        // }

                                        // This is the minuses from the ..., or expression list if they exist
                                        let mut new_subs = res.1.clone();
                                        new_subs.extend(minus_mods);
                                        let mut new_wits = res.2.clone();
                                        new_wits.push(GenericWitnessTree::Wit(
                                            Node(
                                                *rnode_arglist_nodeindex,
                                                match pim {
                                                    true => EdgeType::PrevSibling,
                                                    false => EdgeType::Default,
                                                },
                                            ),
                                            vec![],
                                            vec![],
                                            vec![],
                                        ));
                                        let res = Rc::new((res.0.clone(), new_subs, new_wits));

                                        // res = (res.0, res.1, )
                                        triple_acc = Some(res);
                                    }
                                    // eprintln!("tmp_triple - {:?}", triple_acc);
                                }
                            }
                            if let Some(t) = triple_acc {
                                ret_triples.push(t);
                            }
                        }

                        // Not sure the pim is necessary
                        let ret_triples_from_one_rnodearglist = ret_triples
                            .into_iter()
                            .map(|triple| {
                                Rc::new((
                                    Node(
                                        *rnode_arglist_nodeindex,
                                        match pim {
                                            true => EdgeType::PrevSibling,
                                            false => EdgeType::Default,
                                        },
                                    ),
                                    triple.1.clone(),
                                    triple.2.clone(),
                                ))
                            })
                            .collect_vec();
                        // tmp_triple should always have one element
                        rettriple.extend(ret_triples_from_one_rnodearglist);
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
        DebugInfo,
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

// This also checks for array exprs
pub fn get_arglists_and_paramlists<'a>(flow: &'a Rflow<'a>) -> Vec<NodeIndex> {
    return flow.nodes().iter().fold(vec![], |mut acc, i| {
        let node = flow.get_node(*i);
        match node.data().rnode() {
            Some(rnode) => {
                if rnode.has_kind(&SyntaxKind::ARG_LIST)
                    || rnode.has_kind(&SyntaxKind::PARAM_LIST)
                    || rnode.has_kind(&SyntaxKind::ARRAY_EXPR)
                {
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
    debug: DebugInfo,
    first_and: bool,
) -> TripleList<Rflow<'a>, Substitution, Predicate> {
    // let inherited_bindings: Vec<Rc<GenericSubst<MetavarName, BoundValue>>> = inherited_bindings
    //     .iter()
    //     .map(|x| Rc::new(GenericSubst::Subst(x.metavarinfo, BoundValue::Sub(x.rnode))))
    //     .collect_vec();
    let arglists = get_arglists_and_paramlists(flow);
    let mut engine = CTL_ENGINE::<Rflow<'a>, Substitution, Predicate>::new(
        flow,
        debug,
        inherited_bindings,
        arglists.as_slice(),
    );
    let model = &model_for_ctl(flow);
    let tmp = engine.sat(model, ctl, vec![], first_and);
    return tmp;
}
