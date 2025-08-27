// SPDX-License-Identifier: GPL-2.0

use std::vec;
use std::{fmt, rc::Rc};

use itertools::Itertools;
use ra_parser::SyntaxKind;
use regex::Regex;

use crate::dprintln;
use crate::parsing_rs::ast_rs::vec_rnode_eq;
use crate::{
    debugcocci, fail,
    parsing_cocci::ast0::{Mcodekind, Pluses, Snode},
    parsing_cocci::ast0::{MetaVar, MetavarName},
    parsing_rs::ast_rs::Rnode,
};

type _Tag = SyntaxKind;

//This array is used for special matching cases where we want to continue matching
//even if the node types do not match
const _EXCEPTIONAL_MATCHES: [(_Tag, _Tag); 0] = [];

#[derive(Clone, Eq, Hash)]
pub enum BindingValue {
    PyString(String),
    Rnode(Rc<Rnode>),
    VecRnode(Vec<Rc<Rnode>>), // VecRnodes(Vec<Rc<Rnode>>),
}

impl BindingValue {
    pub fn to_string(&self) -> String {
        return match self {
            BindingValue::PyString(st) => st.to_owned(),
            BindingValue::Rnode(rnode) => rnode.getstring(),
            BindingValue::VecRnode(rnodes) => match rnodes.len() {
                0 => return String::new(),
                1 => return rnodes[0].to_string(),
                _ => {
                    let (start, end) = (
                        if rnodes[0].has_kind(&SyntaxKind::COMMA) {
                            1
                        } else {
                            0
                        },
                        (if rnodes[rnodes.len() - 1].has_kind(&SyntaxKind::COMMA) {
                            rnodes.len() - 1
                        } else {
                            rnodes.len()
                        }),
                    );

                    rnodes[start..end].iter().map(|rnode| rnode.getstring()).join("")
                }
            },
        };
    }

    pub fn to_string_vec(&self) -> Option<Vec<String>> {
        return match self {
            BindingValue::VecRnode(rnodes) => match rnodes.len() {
                0 => return Some(vec![String::new()]),
                1 => return Some(vec![rnodes[0].to_string()]),
                _ => {
                    let (start, end) = (
                        if rnodes[0].has_kind(&SyntaxKind::COMMA) {
                            1
                        } else {
                            0
                        },
                        (if rnodes[rnodes.len() - 1].has_kind(&SyntaxKind::COMMA) {
                            rnodes.len() - 1
                        } else {
                            rnodes.len()
                        }),
                    );

                    Some(
                        rnodes[start..end]
                            .iter()
                            .map(|rnode| rnode.getstring())
                            .collect_vec(),
                    )
                }
            },
            _ => None,
        };
    }
}

impl PartialEq for BindingValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::PyString(l0), Self::PyString(r0)) => l0 == r0,
            (Self::Rnode(l0), Self::Rnode(r0)) => l0 == r0,
            (Self::VecRnode(a), Self::VecRnode(b)) => vec_rnode_eq(a, b),
            _ => false,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct MetavarBinding {
    pub metavarinfo: MetavarName,
    pub value: BindingValue,
    pub neg: bool,
}

impl fmt::Debug for MetavarBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_fmt(format_args!(
            "{}.{} -> {}",
            self.metavarinfo.rulename,
            self.metavarinfo.varname,
            self.value.to_string()
        ))
    }
}

impl<'a> MetavarBinding {
    pub fn new(rname: String, varname: String, rnode: Rnode) -> MetavarBinding {
        return MetavarBinding {
            metavarinfo: MetavarName {
                rulename: rname,
                varname: varname.to_string(),
                alias: varname,
            },
            value: BindingValue::Rnode(Rc::new(rnode)),
            neg: false,
        };
    }

    pub fn from_subs(mvar: MetavarName, rnode: Rc<Rnode>, neg: bool) -> MetavarBinding {
        return MetavarBinding {
            metavarinfo: mvar,
            value: BindingValue::Rnode(rnode),
            neg,
        };
    }

    pub fn equals(&self, rnode: &Rnode) -> bool {
        match &self.value {
            BindingValue::PyString(val) => val.trim() == rnode.getstring().trim(),
            BindingValue::Rnode(rnodea) => rnodea.equals(rnode),
            BindingValue::VecRnode(_rnodes) => {
                dprintln!("Should not compare rnode with vec<rnode>.");
                panic!()
            }
        }
    }

    pub fn into_parts_rnode(self) -> (MetavarName, Rc<Rnode>) {
        match self.value {
            BindingValue::PyString(_) => panic!("[Internal Error] Cannot convert string into rnode."),
            BindingValue::VecRnode(_) => panic!("[Internal Error] Cannot convert vec<rnode> into rnode."),
            BindingValue::Rnode(rnode) => return (self.metavarinfo, rnode),
        }
    }

    pub fn rnode_value_owned(self) -> Rc<Rnode> {
        match self.value {
            BindingValue::PyString(_) => panic!("[Internal Error] Cannot convert string into rnode."),
            BindingValue::VecRnode(_) => panic!("[Internal Error] Cannot convert vec<rnode> into rnode."),
            BindingValue::Rnode(rnode) => return rnode,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Modifiers {
    pub minuses: Vec<(usize, usize)>,           //start, end
    pub pluses: Vec<(usize, bool, Vec<Snode>)>, //pos, isbefore?, actual plusses
}

impl std::fmt::Debug for Modifiers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.minuses.len() != 0 {
            let _ = write!(f, "-{:?} ", self.minuses);
        }

        if self.pluses.len() != 0 {
            let _ = write!(f, "+{:?} ", self.pluses);
        }
        write!(f, "")
    }
}

impl Modifiers {
    pub fn add_modifs(&mut self, m: Modifiers) {
        self.minuses.extend(m.minuses);
        self.pluses.extend(m.pluses);
    }
}

#[derive(Clone)]
pub struct Environment {
    pub failed: bool,
    pub bindings: Vec<MetavarBinding>,
    pub modifiers: Modifiers,
}

impl fmt::Debug for Environment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.failed {
            f.write_str("FAILED ENVIRONMENT")
        } else {
            f.debug_struct("Environment")
                .field("Bindings", &self.bindings)
                .field("Modifiers", &self.modifiers)
                .finish()
        }
    }
}

impl<'a> Environment {
    pub fn add(&mut self, env: Self) {
        for binding in env.bindings {
            // if !self.bindings.iter().any(|x| x.metavarinfo.varname == binding.metavarinfo.varname) {
            self.bindings.push(binding);
            // }
        }
        //self.bindings.extend(env.bindings);
        self.modifiers.minuses.extend(env.modifiers.minuses);
        self.modifiers.pluses.extend(env.modifiers.pluses);
    }

    pub fn addbinding(&mut self, binding: MetavarBinding) {
        self.bindings.push(binding);
    }

    pub fn addbindings(&mut self, bindings: &Vec<&MetavarBinding>) {
        for &binding in bindings {
            self.bindings.push(binding.clone());
        }
    }

    pub fn new() -> Environment {
        Environment {
            failed: false,
            bindings: vec![],
            modifiers: Modifiers {
                minuses: vec![],
                pluses: vec![],
            },
        }
    }

    pub fn failed() -> Vec<Environment> {
        vec![Environment {
            failed: true,
            bindings: vec![],
            modifiers: Modifiers {
                minuses: vec![],
                pluses: vec![],
            },
        }]
    }

    pub fn clonebindings(&self) -> Environment {
        Environment {
            failed: false,
            bindings: self.bindings.clone(),
            modifiers: Modifiers {
                minuses: vec![],
                pluses: vec![],
            },
        }
    }

    // pub fn split_bindings(&self, env: Vec<Self>) -> Vec<Self> {}
}

enum MetavarMatch<'a, 'b> {
    Fail,
    Maybe(&'b Snode, &'a Rnode), // Not sure if this is still needed
    MetavarMatch,
    InheritedMetavarMatch(Vec<Environment>),
    TokenMatch,
}

/// This checks for any pluses attached to the SEMANTIC PATCH CODE
/// If so it marks the corresponding position in the RUST CODE
/// and stores it along with the plus code in env
pub fn addplustoenv(a: &Snode, b: &Rnode, env: &mut Environment) {
    match &a.wrapper.mcodekind {
        Mcodekind::Context(avec, bvec) => {
            if avec.len() != 0 {
                env.modifiers
                    .pluses
                    .push((b.wrapper.info.charstart, true, avec.clone()));
            }
            if bvec.len() != 0 {
                env.modifiers
                    .pluses
                    .push((b.wrapper.info.charend, false, bvec.clone()));
            }
        }
        Mcodekind::Minus(pluses) => {
            //This is a replacement
            if pluses.len() != 0 {
                // // eprintln!(
                //     "shinonuga {}",
                //     pluses
                //         .iter()
                //         .fold(String::new(), |mut acc, next| {acc.push_str(&next.getstring()); acc})
                // );
                env.modifiers
                    .pluses
                    .push((b.wrapper.info.charstart, true, pluses.clone()));
            }
        }
        _ => {}
    }
}

fn _addexplustoenv(b: &Rnode, pluses: Pluses, env: &mut Environment) {
    if pluses.0.len() > 0 {
        env.modifiers
            .pluses
            .push((b.wrapper.info.charstart, true, pluses.0));
    }
    if pluses.1.len() > 0 {
        env.modifiers
            .pluses
            .push((b.wrapper.info.charend, false, pluses.1));
    }
}

pub fn types_equal(ty1: &str, ty2: &str) -> bool {
    let pattern = Regex::new(ty1).unwrap();
    pattern.is_match(ty2)
}

fn tokenf(_a: &Snode, _b: &Rnode) -> Vec<MetavarBinding> {
    return vec![];
}

pub struct Looper {}

impl<'a, 'b> Looper {
    pub fn new(_tokenf: fn(&'a Snode, &'a Rnode) -> Vec<MetavarBinding>) -> Looper {
        Looper {}
    }

    //this function decides if two nodes match, fail or have a chance of matching, without
    //going deeper into the node.
    fn workon(
        &self,
        node1: &'b Snode,
        node2: &'a Rnode,
        inherited_environments: &Vec<&Environment>,
    ) -> MetavarMatch<'a, 'b> {
        // STALE COMMENT v
        // Metavar checking will be done inside the match
        // block below
        // to note: node1 and node2 are of the same SyntaxKind(probably)
        // If not it is because node1 is a wildcard or
        // their kinds exist in EXCEPTINAL_MATCHES

        match &node1.wrapper.metavar {
            crate::parsing_cocci::ast0::MetaVar::NoMeta => {
                if node2.children.is_empty()
                //end of node
                {
                    // println!("{:?}========{}", node2.kind(), node2.astnode.to_string());

                    if node1.totoken() != node2.totoken() {
                        // // eprintln!("FAILED==== {}:{:?} {}:{:?}",
                        //     node1.totoken(),
                        //     node1.kinds(),
                        //     node2.totoken(),
                        //     node2.kinds());
                        //basically checks for tokens
                        return MetavarMatch::Fail;
                    } else {
                        // // eprintln!(
                        //     "mcts - {}:{:?} {}:{:?}",
                        //     node1.totoken(),
                        //     node1.kinds(),
                        //     node2.totoken(),
                        //     node2.kinds()
                        // );
                        return MetavarMatch::TokenMatch;
                    }
                }
                return MetavarMatch::Maybe(node1, node2); //not sure
            }
            metavar => {
                // If this variable is present in inherited_environments and the values match then
                // push the whole env into new binding

                if metavar.isinherited() {
                    let mut new_envs = vec![];
                    for env in inherited_environments {
                        if env
                            .bindings
                            .iter()
                            .any(|x| (x.metavarinfo.matches_mvar(&metavar.getminfo().0)) && x.equals(&node2))
                        {
                            new_envs.push((*env).clone());
                        }
                    }
                    if new_envs.is_empty() {
                        return MetavarMatch::Fail;
                    }
                    return MetavarMatch::InheritedMetavarMatch(new_envs);
                }
                match metavar {
                    MetaVar::Exp(_info) => {
                        if node2.isexpr() {
                            return MetavarMatch::MetavarMatch;
                        }
                        return MetavarMatch::Maybe(node1, node2);
                    }
                    MetaVar::ExpList(_info) => {
                        if node2.has_kind(&SyntaxKind::ARG_LIST) {
                            return MetavarMatch::MetavarMatch;
                        }
                        return MetavarMatch::Maybe(node1, node2);
                    }
                    MetaVar::Id(_info) => {
                        if node2.isid() {
                            return MetavarMatch::MetavarMatch;
                        }
                        return MetavarMatch::Maybe(node1, node2);
                    }
                    MetaVar::Lifetime(_info) => {
                        if node2.islifetime() {
                            return MetavarMatch::MetavarMatch;
                        }
                        return MetavarMatch::Maybe(node1, node2);
                    }
                    MetaVar::Type(_info) => {
                        if node2.istype() {
                            return MetavarMatch::MetavarMatch;
                        }
                        return MetavarMatch::Maybe(node1, node2);
                    }
                    MetaVar::Parameter(_info) => {
                        if node2.isparam() {
                            return MetavarMatch::MetavarMatch;
                        }
                        return MetavarMatch::Maybe(node1, node2);
                    }
                    MetaVar::Adt(tyname1, _info) => {
                        // panic!("{} --- {:?}", tyname1, &node2.wrapper.get_type());
                        if let Some(tyname2) = &node2.wrapper.get_type() {
                            if types_equal(tyname1, tyname2) {
                                return MetavarMatch::MetavarMatch;
                            }
                        }

                        //Will go deeper for both other types and
                        //Non types like blocks
                        return MetavarMatch::Maybe(node1, node2);
                    }
                    MetaVar::NoMeta => {
                        panic!("Should never occur");
                        //since no meta has been taken care of in the previous match
                    }
                }
            }
        }
    }
}

pub fn visitrnode_tmp<'a>(
    nodea: &Vec<Vec<Snode>>,
    nodeb: &'a Rnode,
    f: &dyn Fn(&Vec<Vec<Snode>>, &Vec<&'a Rnode>) -> (Vec<Environment>, bool),
) -> Vec<Environment> {
    let mut environments = vec![];
    let nodebchildren = &mut nodeb.children.iter();

    loop {
        let tmp = f(nodea, &nodebchildren.clone().collect_vec()); //CLoning an Iter only clones the references inside

        if tmp.1 {
            environments.extend(tmp.0);
        }

        if let Some(child) = nodebchildren.next() {
            environments.extend(visitrnode_tmp(nodea, child, f));
        } else {
            break;
        }
    }
    return environments;
}

pub fn visitrnode(
    nodea: &Vec<&Snode>, //Should be a statement list
    nodeb: &Rnode,
    f: &dyn Fn(&Vec<&Snode>, &Vec<&Rnode>) -> Environment,
) -> Vec<Environment> {
    let mut environments = vec![];
    let nodebchildren = &mut nodeb.children.iter();

    loop {
        let tmp = f(nodea, &nodebchildren.clone().collect_vec()); //CLoning an Iter only clones the references inside
        if !tmp.failed {
            // // eprintln!("successful");
            environments.push(tmp);
        }

        if let Some(child) = nodebchildren.next() {
            environments.extend(visitrnode(nodea, child, f));
        } else {
            break;
        }
    }
    return environments;
}

// pub fn match_expr_lists<'a>(mvar: &MetaVar, rnode: &'a Rnode) -> Vec<Environment> {
//     fn aux(rnode: &Rnode) -> Vec<Environment> {
//         assert!(rnode.has_kind(&SyntaxKind::ARG_LIST));

//         let args = &rnode.children;
//         if len(args) == 2 {
//             return vec![]
//         }
//         else {
//             // bind metavar to whole arglist
//         }
//     }

//     fn visit(rnode: &Rnode) {
//         if rnode.isexprlist() {
//             let ll = rnode.children.len();
//             let argslist = &rnode.children[ll - 1];
//         }
//     }
// }

// Verify with Julia. If there is a match with a metavariable and it is inherited from another rule
// Then return all environments that contain that variable with that binding.
pub fn match_nodes(
    nodea: &Snode,
    nodeb: &Rnode,
    inherited_environments: &Vec<&Environment>,
) -> Vec<Environment> {
    let looper = Looper::new(tokenf);
    let mut ienv = Environment::new();
    // ienv.addbindings(&inherited_environments.iter().collect_vec());
    // let envs = visitrnode(&nodea, nodeb, f);
    let metavarmatch = looper.workon(&nodea, &nodeb, inherited_environments);

    match metavarmatch {
        MetavarMatch::Fail => fail!(),
        MetavarMatch::Maybe(_a, _b) => {
            fail!()
        }
        MetavarMatch::MetavarMatch => {
            let minfo = nodea.wrapper.metavar.getminfo();
            debugcocci!(
                "Possibly Binding {} to {}.{}",
                nodeb.getstring(),
                minfo.0.rulename.to_string(),
                minfo.0.varname.to_string()
            );

            let binding = MetavarBinding::new(
                minfo.0.rulename.to_string(),
                minfo.0.varname.to_string(),
                nodeb.clone(),
            );

            match nodea.wrapper.mcodekind {
                Mcodekind::Minus(_) | Mcodekind::Star => {
                    ienv.modifiers.minuses.push(nodeb.getpos());
                }
                Mcodekind::Plus | Mcodekind::Context(_, _) | Mcodekind::FakeMod => {}
            }

            addplustoenv(nodea, nodeb, &mut ienv);
            ienv.addbinding(binding);
        }
        MetavarMatch::InheritedMetavarMatch(mut newenvs) => {
            match nodea.wrapper.mcodekind {
                Mcodekind::Minus(_) | Mcodekind::Star => {
                    newenvs.iter_mut().for_each(|ienv| {
                        ienv.modifiers.minuses.push(nodeb.getpos());
                    });
                }
                Mcodekind::Plus | Mcodekind::Context(_, _) | Mcodekind::FakeMod => {}
            }

            newenvs.iter_mut().for_each(|ienv| {
                addplustoenv(nodea, nodeb, ienv);
            });
            return newenvs;
        }
        MetavarMatch::TokenMatch => {
            addplustoenv(nodea, nodeb, &mut ienv);
            match nodea.wrapper.mcodekind {
                Mcodekind::Minus(_) | Mcodekind::Star => {
                    ienv.modifiers.minuses.push(nodeb.getpos());
                }
                Mcodekind::Plus | Mcodekind::Context(_, _) | Mcodekind::FakeMod => {}
            }
        }
    }

    vec![ienv]
}
