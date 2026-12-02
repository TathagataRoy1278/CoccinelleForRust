use std::rc::Rc;

use itertools::{Itertools};
use ra_parser::SyntaxKind;
use regex::Regex;

use crate::{
    commons::{
        info::{MINUS_MOD_END, MINUS_MOD_START, Modkind, PLUS_MOD_END, PLUS_MOD_START},
        util::{self, attach_pluses_back, attach_pluses_front, collecttree, range_in, worksnode},
    }, ctl::{
        ctl_ast::{GenericCtl, GenericSubst},
        ctl_engine::{Pred, Subs},
        wrapper_ctl::make_ctl_simple,
    }, debugcocci, engine::ctl_cocci::{BoundValue, Predicate}, parsing_cocci::{
        ast0::{FakeData, Mcodekind, RuleType, SnodeMutRef, wrap_root},
        disjunctions::{expand_disj, resolve_snodes},
        lexer::CocciLexer,
        smpl_grammar::{DisjBranch, PatchBody},
    }, smpl_grammar
};

use super::{
    ast0::{MetaVar, MetavarName, MetavarType, Snode},
    disjunctions::ModRange,
    smpl_grammar::Dots,
};

#[derive(Clone)]
pub enum RuleBody {
    PatchBody(Patch),
    PythonBody(String),
}

impl<'a> RuleBody {
    pub fn to_patch_ref(&'a self) -> &'a Patch {
        match self {
            RuleBody::PatchBody(patch) => return patch,
            RuleBody::PythonBody(_) => panic!("Cannot convert patch to String"),
        }
    }

    pub fn to_patch_mut_ref(&'a mut self) -> &'a mut Patch {
        match self {
            RuleBody::PatchBody(patch) => return patch,
            RuleBody::PythonBody(_) => panic!("Cannot convert patch to String"),
        }
    }

    pub fn to_python_ref(&'a self) -> &'a String {
        match self {
            RuleBody::PatchBody(_) => panic!("Cannot convert String to patch"),
            RuleBody::PythonBody(code) => return code,
        }
    }

    pub fn to_patch(self) -> Patch {
        match self {
            RuleBody::PatchBody(patch) => return patch,
            RuleBody::PythonBody(_) => panic!("Cannot convert patch to String"),
        }
    }

    pub fn to_python(&self) -> String {
        match self {
            RuleBody::PatchBody(_) => panic!("Cannot convert String to patch"),
            RuleBody::PythonBody(code) => return code.to_string(),
        }
    }
}

#[derive(Clone)]
pub struct Patch {
    pub minus: Snode,
    pub plus: Snode,
}

#[derive(Clone)]
pub struct Rule {
    pub name: String,
    pub dependson: Dep,
    pub metavars: Vec<MetaVar>,
    pub unusedmetavars: Vec<MetaVar>,
    pub body: RuleBody,
    pub freevars: Vec<MetaVar>,
    pub usedafter: Vec<MetaVar>,
    pub usedrules: Vec<String>,
    pub ruletype: RuleType,
    pub ctl: GenericCtl<
        <Predicate as Pred>::ty,
        <Rc<GenericSubst<MetavarName, BoundValue>> as Subs>::Mvar,
        Vec<String>,
    >,
}

#[derive(Clone)]
pub enum Dep {
    None,
}

fn insert_dots(node: &mut Snode, dots: &Dots, offset: usize) -> bool {
    // eprintln!(
    //     "{} {:?} {:?} {}",
    //     &node.getstring().chars().take(80).collect::<String>(),
    //     node.wrapper.info.pos_info,
    //     dots,
    //     offset
    // );
    let mut toins = None;
    if node.children.len() == 0 {
        return false;
    } else if node.children.len() == 1 {
        return insert_dots(&mut node.children[0], dots, offset);
    } else {
        let clen = node.children.len();
        // checking the first child before checking in between
        // children
        if insert_dots(&mut node.children[0], dots, offset) {
            return true;
        }

        // Rest of the children
        for i in 1..clen {
            let index = offset + dots.get_index() + 1;
            // eprintln!(
            //     "{:?}:{} [{}] {}:{:?}",
            //     node.children[i - 1].getstring(),
            //     node.children[i - 1].wrapper.get_cend(),
            //     index,
            //     node.children[i].get_offset(),
            //     node.children[i].getstring()
            // );
            let lchild = &node.children[i - 1];
            let rchild = &node.children[i];
            // eprintln!("lchild - {}:{:?} and {}:{:?} -- {}", lchild.getstring(), lchild.wrapper.get_cend(), rchild.getstring(), rchild.get_offset(), index);
            if index > lchild.wrapper.get_cend() && index <= rchild.get_offset()
            //checks if the dots are present between two children
            {
                toins = Some((i, index));
                break;
            }
            // if child.wrapper.info.pos_info.offset == offset + dots + 2 {
            //     toins = Some(i);
            //     break;
            // }
            if insert_dots(&mut node.children[i], dots, offset) {
                return true;
            }
        }
        if toins.is_some() {
            let (index, pos) = toins.unwrap();
            debugcocci!(
                "Inserted Dots before element {}:{:?}",
                node.children[index].getstring(),
                node.children[index].kinds()
            );
            let dots = match dots {
                Dots::Dots(_) => Snode::make_dots(Mcodekind::Context(vec![], vec![]), (pos, pos + 1)),
                Dots::MDots(_) => Snode::make_dots(Mcodekind::Minus(vec![]), (pos, pos + 1)),
                Dots::CDots(_) => Snode::make_comma_dots(Mcodekind::CommaDots, (pos, pos+1)),
            };
            node.children.insert(index, dots);
            return true;
        } else {
            return false;
        }
    }
}

fn attach_pluses_front_disj(node: &mut SnodeMutRef, plus: Vec<Snode>) {
    if plus.is_empty() {
        return;
    }
    match node {
        SnodeMutRef::Snode(snode) => attach_pluses_front(snode, plus),
        SnodeMutRef::Disj(_, items) => {
            // for each branch we try to insert the plus at the front(first elem)
            for branch in items {
                attach_pluses_front_disj(&mut branch[0], plus.clone());
            }
        },
    }
}


impl Patch {
    // In many cases Dots need to be represented by an ident
    // and not a comment, so this does that
    pub fn fix_dots(&mut self) {
        let f = &mut |node: &mut Snode, _| {
            if node.has_kind(&SyntaxKind::TUPLE_EXPR) && node.children[1].dot_data.is_dots(){
                //TupleKind always has atleast two children because of the Parens
                node.change_kinds(&[SyntaxKind::PAREN_EXPR]);
            }
        };

        worksnode(&mut self.minus, (), f);
        worksnode(&mut self.plus, (), f);
    }

    pub fn fix_arglist_mvars(&mut self) {
        fn aux(node: &mut Snode) {
            if node.has_kind(&SyntaxKind::CALL_EXPR) {
                let ll = node.children.len();
                let mut arglist = node.children.remove(ll - 1);
                if arglist.children.len() == 3 && arglist.children[1].isexprlist() {
                    let argmvar = arglist.children.remove(1);
                    node.children.remove(ll-1);
                    node.children.push(argmvar);
                }
            }
            node.children.iter_mut().for_each(|x| aux(x));
        }

        aux(&mut self.minus);
        aux(&mut self.plus);
    }

    // Remember that the only nodes with freevariables no empty before this call
    // is the actual metavars which are present at the leaves of the AST
    fn get_freevars(&mut self, metavars: &Vec<MetaVar>) -> Vec<(MetavarName, usize)> {
        fn set<'a>(
            node: &'a mut Snode,
            metavars: Vec<(&MetavarName, usize)>,
            res: &mut Vec<(MetavarName, usize)>,
        ) {
            // eprintln!("Visitng - {:?}", node.kinds());
            if node.children.is_empty() && node.wrapper.metavar.isnotmeta() {
                return;
            } else {
                node.children
                    .iter_mut()
                    .for_each(|x| set(x, metavars.clone(), res));
                let mut counts = metavars;

                // ExprLists are a special case where the freevar index must be inserted
                // at a node above in case there is only one expr_list variable. This is
                // because, if its not done, the Ex is attached right next to the expr_list
                // and it gets lost during conversion to AstMatch/ArgList and determining
                // this stuff in wrapper_ctl.rs will be needlessly complicated. So here we
                // have a list of expr_list metavars which occur only once inside the list
                // because for the ones which happen more than once are already elevated
                // because a > 1 as seen in the lower check
                let mut expr_lists = vec![];

                // Go to each child branch and check if they contain
                // any metavariable. If two branches contain the same metavariable,
                // the freevars must be updated.
                node.children.iter().for_each(|x| {
                    // freevars for the children have been already set from
                    // the set command
                    let freevars = &x.wrapper.freevars;
                    if x.wrapper.metavar.gettype() == "expression_list" {
                        expr_lists.push(x.wrapper.metavar.getminfo().0.clone());
                    }
                    freevars.iter().for_each(|x| {
                        counts.iter_mut().for_each(|y| {
                            if y.0 == &x.getminfo().0 {
                                y.1 += 1;
                            }
                        })
                    });

                    // THIS IS A HASHSET EXTEND
                    node.wrapper.freevars.extend(freevars.clone());
                });

                // for each
                res.iter_mut().for_each(|(x, y)| {
                    // unwrap here because c contains all metavars
                    let a = counts.iter().find(|(mvar, _)| mvar == &x).unwrap().1;

                    // if expr_list appears only once inside the arglist or paramlist then
                    // set the freevar index to the parent instead of setting it inside it
                    if a==1 && expr_lists.contains(x) {
                       *y = node.wrapper.index; 
                    }
                    // This ignores the inherited variables because thy had been set to -1 prior to being
                    // send into set
                    else if a > 1 || (*y == 0 && node.is_metavar() && node.getstring() == x.varname) {
                        // If a new branch is merged or a metavariable has been
                        // encountered and it is unintialised. The second one for cases
                        // where mvar is present in only one location
                        *y = node.wrapper.index;

                        // eprintln!(
                        //     "set index {} {} for {:?}",
                        //     node.wrapper.index,
                        //     x,
                        //     node.getstring()
                        // );
                    }
                });
            }
        }

        let mut m = metavars
            .iter()
            .map(|x| {
                if !x.isinherited() {
                    (x.getminfo().0.clone(), 0)
                } else {
                    (x.getminfo().0.clone(), usize::MAX)
                }
            })
            .collect_vec();
        let c = metavars.iter().map(|x| (&x.getminfo().0, 0)).collect_vec();
        set(&mut self.minus, c, &mut m);
        m
    }

    fn setmetavars(&mut self, metavars: &Vec<MetaVar>) {
        fn setmetavars_aux(node: &mut Snode, metavars: &Vec<MetaVar>) {
            let mut work = |node: &mut Snode| {
                //The if statement below lists the types of metavariables allowed
                if node.isexpr() || node.istype() || node.isid() || node.islifetime() || node.isparam() || node.isexprlist() {
                    let stmp = node.getstring().replace(" ", ""); //FIX ME should not convert to string before checking
                    if let Some(mvar) = metavars.iter().find(|x| x.getname() == stmp) {
                        debugcocci!("MetaVar found - {:?}", mvar);
                        node.wrapper.metavar = mvar.clone();
                        node.wrapper.freevars.insert(mvar.clone());
                    }
                }
            };
            util::worktree(node, &mut work);
        }

        setmetavars_aux(&mut self.plus, metavars);
        setmetavars_aux(&mut self.minus, metavars);
    }

    // fn set_minus(&mut self) {
    //     fn aux(node: &mut Snode, modkind: ModKind) {
    //         // if node.
    //     }
    // }
    fn _make_snodes_from_str(minusbuf: &str, plusbuf: &str) -> Patch {
        fn aux(st: &str) -> Snode {
            match wrap_root(st) {
                Ok(node) => node,
                Err(errs) => {
                    let mut new_str = String::new();
                    // Handle Params TODO
                    errs.iter().for_each(|x| new_str.push_str(&x.node_str));

                    panic!("Errors encounteresd while parsing cocci.\n{}\n", new_str)
                }
            }
        }
        Patch {
            minus: aux(minusbuf),
            plus: aux(plusbuf),
        }
    }

    pub fn remove_comma_around_exprlist_mvar(&mut self) {
        fn aux(node: &mut Snode) {
            let mut inds_to_remove = vec![];

            if node.has_kind(&SyntaxKind::ARG_LIST) {
                let l = node.children.len();
                for (ind, child) in node.children.iter().enumerate() {
                    if child.is_mvar_exprlist() {
                        if ind == l - 2 && node.children[ind - 1].has_kind(&SyntaxKind::COMMA){
                            // before rparen
                            // assert!(node.children[ind - 1].has_kind(&SyntaxKind::COMMA));
                            inds_to_remove.push(ind - 1);
                        }
                        else {
                            // Not at right end os the arg list, so can remove the comma after
                            if node.children[ind + 1].has_kind(&SyntaxKind::COMMA) {
                                inds_to_remove.push(ind + 1);
                            }
                        }
                    }
                }

                // inds_is_sorted
                inds_to_remove.sort_unstable();
                inds_to_remove.iter().rev().for_each(|ind| {node.children.remove(*ind);});
            }
            else {
                node.children.iter_mut().for_each(|x| aux(x));
            }
        }

        aux(&mut self.minus);
        aux(&mut self.plus);
    }

    pub fn group_dots(&mut self) {
        self.minus = group_dots_and_rev(&self.minus);
        fn rev(node: &mut Snode){
            node.children.iter_mut().for_each(|node| rev(node));
            node.children.reverse();
            // node.children = children;
        }
        rev(&mut self.minus);
    }

    pub fn set_pos_to_dots(&mut self) {
        let mut f = |x: &mut Snode, _| {
            if x.dot_data.is_dots(){
                let pinfo = &mut x.wrapper.info.pos_info;
                pinfo.cstart = x.children[0].wrapper.info.pos_info.cstart;
                pinfo.cend = x.children[0].wrapper.info.pos_info.cend;
                pinfo.offset = x.children[0].wrapper.info.pos_info.offset;

            }
        };

        worksnode(&mut self.minus, (), &mut f)
    }

    pub fn process_dots(&mut self) {
        // Plus has already been assimiliated into minus
        self.group_dots();
        process_dots_plus(&mut self.minus);
        self.set_pos_to_dots();
    }

    pub fn replace_mod_comments(&mut self) {
        //This removes the padding comments //****** which are
        // inserted during the handle_mods phase. They ensure that
        // The indices are maintianed when disjiunctions are resolved.

        // But why do they need to be removed?
        fn aux(snode: &mut Snode) {
            snode.children.iter_mut().for_each(|x| aux(x));

            // Removes comments
            // Basically keeps nodes if they are not comments or are one of the following: disj, dots, fake-node
            for child in snode.children.iter_mut() {
                if child.is_real_comment() {
                    *child = Snode::make_fake(FakeData::ModFake);
                }
            }

            // Collapses nodes
            if snode.children.len() == 1
                && !snode.is_disj
                && snode.is_not_fake()
                && !snode.dot_data.is_dots()
                && !(snode.has_kind(&SyntaxKind::BLOCK_EXPR) && snode.has_kind(&SyntaxKind::STMT_LIST))
            {
                // So that it doesnt collapse the top level stmtlist whose braces have been removed
                let child = snode.children.remove(0);
                snode.kind.extend(child.kinds());

                snode.children = child.children;
                snode.wrapper.setmodkind(child.wrapper.mcodekind.to_modkind());
                snode.asttoken = child.asttoken;
            }
        }
        aux(&mut self.minus);
        aux(&mut self.plus);
    }

    // pub fn process_disjs(self, _has_type: bool) -> Self {
    //     super::disjunctions::process_disjs_old(self, _has_type)
    // }

    //remove let from around the type
    pub fn striplet(&mut self, hastype: bool) {
        if !hastype {
            return;
        }

        fn striplet_aux(node: &mut Snode) {
            //at this point node is a SourceFile
            //with a function with a stmtlist without braces
            let stmtlist = &mut node.children[3]; //function
            if stmtlist.children.len() == 0 {
                //handles empty type patches
                //Either no type or only minus
                return;
            }
            stmtlist.children = vec![stmtlist.children[0] //letstmt
                .children[3]
                .clone()] //Type;
        }
        striplet_aux(&mut self.plus);
        striplet_aux(&mut self.minus);
    }

    pub fn remove_fake_mods(&mut self) {
        fn aux(snode: &mut Snode) {
            snode.children.iter_mut().for_each(|x| aux(x));

            // Removes comments
            snode.children.retain(|i| !i.is_modfake());

            // Collapses nodes
            if snode.children.len() == 1
                && !snode.is_disj
                && snode.is_not_fake()
                && !snode.dot_data.is_dots()
                && !(snode.has_kind(&SyntaxKind::BLOCK_EXPR) && snode.has_kind(&SyntaxKind::STMT_LIST))
            {
                let child = snode.children.remove(0);
                snode.kind.extend(child.kinds());

                snode.children = child.children;
                snode.wrapper.setmodkind(child.wrapper.mcodekind.to_modkind());
                snode.asttoken = child.asttoken;
            }
        }
        // Only minus is done and not plus because all the information has been transferred to the minus
        // tree from the tagplus function
        aux(&mut self.minus);
        aux(&mut self.plus);
    }

    // This is how it works
    // We have two lists of minus and plus nodes. We loop through the two lists in the following manner
    // At a high level, if two nodes are context nodes we advance the pointers in both the lists
    // context and plus -> plus is advanced
    // minus and anything -> minus is advanced. This has higher precedence than plus, thus
    // if the there is a minus modkind, we assert that all previous pluses have already been attached
    //
    pub fn tag_plus(&mut self) {
        fn tagplus_aux<'a>(
            achildren1: Vec<SnodeMutRef<'a>>,
            bchildren1: Vec<SnodeMutRef<'a>>,
        ) -> Result<Vec<&'a mut Snode>, ()> {
            // Two important variables to update manually
            // pvec -> holds the current plus buffer
            // lasta -> the last snode to which stuff will be attached if we run out.
            //
            //There is no need to propagate pluses
            //because a plus cannot exist without code around it
            //when a '+' mod is written an ast is pushed at that
            //very level in the tree. That is I cannot write a plus
            //statement after a minus or context code and not have it
            //in a level same as the statement above it even around braces
            let mut pvec: Vec<Snode> = vec![];
            let mut achildren = achildren1.into_iter().peekable();
            let mut bchildren = bchildren1.into_iter().peekable();
            let mut lasta = vec![];
            let mut a = achildren.next();
            let mut b = bchildren.next();
            loop {
                // This is to skip the FakeNodes after processing a batch
                // of mods is done
                match (a, b) {
                    (Some(ak), Some(bk)) => {
                        // eprintln!("========= {:?} {:?}", ak.get_mcodekind(), bk.get_mcodekind());
                        // eprintln!("========= {:?} {:?}", ak.get_snode_ref().map(|x| x.getstring()).unwrap_or(" <None>".to_string()), bk.get_snode_ref().map(|x| x.getstring()).unwrap_or(" <None>".to_string()));
                        // eprintln!("pluses - {pvec:?}");
                        // These checks basically ignore any filler mod comments
                        // if ak.is_modfake() {
                        //     a = achildren.next();
                        //     b = Some(bk);
                        //     continue;
                        // }
                        // if bk.is_modfake() {
                        //     a = Some(ak);
                        //     b = bchildren.next();
                        //     continue;
                        // }

                        if ak.is_disj() || bk.is_disj() {
                            assert!(ak.is_disj() && bk.is_disj());
                            let disjid = ak.get_disj_id().unwrap();

                            // disjunction branches
                            let mut at = ak.get_disj().unwrap();
                            let mut bt = bk.get_disj().unwrap();

                            assert_eq!(at.len(), bt.len(), "[Internal Error] Plus and Minus trees have different Disjunction branch lengths for Disjunction:{}", disjid);
                            let len = at.len();

                            let mut tmp = vec![];
                            // swap_remove used because we dont care about order
                            for _ in 0..len {
                                let mut adchild = at.swap_remove(0);
                                let bdchild = bt.swap_remove(0);
                                attach_pluses_front_disj(&mut adchild[0], pvec.clone());
                                let branch = tagplus_aux(adchild, bdchild).expect(&format!(
                                        "[Error] Error while tagging Disjunction {}",
                                        disjid
                                    ));
                                
                                tmp.extend(branch);
                            }
                            pvec = vec![];
                            lasta = tmp;

                            a = achildren.next();
                            b = bchildren.next();
                        } else {
                            match (&ak.get_mcodekind(), &bk.get_mcodekind()) {
                                (Mcodekind::Minus(_), Mcodekind::FakeMod) => {
                                    //minus code

                                    let msnode = ak.get_snode().unwrap();
                                    attach_pluses_front(msnode, pvec);
                                    pvec = vec![];

                                    if msnode.dot_data.is_dots(){
                                        // This is empty because ...s arent allowed at the end of the patch *YET*
                                        lasta = vec![]
                                    } else {
                                        lasta = vec![msnode];
                                    }
                                    a = achildren.next();
                                    if let Some(achild) = a.as_ref() {
                                        if !achild.get_mcodekind().is_minus() {
                                            // So a is context or fake
                                            // There may be more than 1 fakemod
                                            loop {
                                                b = bchildren.next();
                                                if let Some(bchild) = b.as_ref() {
                                                    if !bchild.get_mcodekind().is_fakemod() {
                                                        break;
                                                    }
                                                }
                                                else {
                                                    break;
                                                }
                                            }
                                        } else {
                                            b = Some(bk);
                                        }
                                    } else {
                                        b = Some(bk);
                                    }
                                }
                                (Mcodekind::FakeMod, Mcodekind::Plus) => {
                                    pvec.push((*bk.get_snode_ref().unwrap()).clone());

                                    b = bchildren.next();

                                    if let Some(bchild) = b.as_ref() {
                                        if !bchild.get_mcodekind().is_plus() {
                                            // So context or fakez
                                            loop {
                                                a = achildren.next();
                                                if let Some(achild) = a.as_ref() {
                                                    if !achild.get_mcodekind().is_fakemod() {
                                                        break;
                                                    }
                                                }
                                                else {
                                                    break;
                                                }
                                            }
                                        } else {
                                            a = Some(ak);
                                        }
                                    } else {
                                        a = Some(ak);
                                    }
                                }
                                (Mcodekind::Context(_, _), Mcodekind::Context(_, _)) | (Mcodekind::CommaDots, Mcodekind::CommaDots) => {
                                    // TODO: Check why this same check is done above
                                    if ak.is_disj() || bk.is_disj() {
                                        assert!(ak.is_disj() && bk.is_disj());
                                        let disjid = ak.get_disj_id().unwrap();
                                        let mut at = ak.get_disj().unwrap();
                                        let mut bt = bk.get_disj().unwrap();

                                        assert_eq!(at.len(), bt.len(), "[Internal Error] Plus and Minus trees have different Disjunction branch lengths for Disjunction:{}", disjid);
                                        let len = at.len();

                                        let mut tmp = vec![];
                                        // swap_remove used because we dont care about order
                                        for _ in 0..len {
                                            tmp.extend(
                                                tagplus_aux(at.swap_remove(0), bt.swap_remove(0)).expect(
                                                    &format!(
                                                        "[Error] Error while tagging Disjunction {}",
                                                        disjid
                                                    ),
                                                ),
                                            );
                                        }
                                        lasta = tmp;

                                        a = achildren.next();
                                        b = bchildren.next();
                                    } else {
                                        // if there are comma dots, wanna avoid binding pluses to them. There must always be atleast some anchor context
                                        // for eg this cant be a patch
                                        // ...
                                        // +a;
                                        // ...

                                        let is_dots = ak.get_snode_ref().unwrap().dot_data.is_dots() || ak.get_snode_ref().unwrap().is_comma_dots();
                                        let snode = ak.get_snode().unwrap();

                                        if is_dots {
                                            lasta.into_iter().for_each(|a| {
                                                attach_pluses_back(a, pvec.clone());
                                            });
                                            lasta = vec![];
                                        } else {
                                            attach_pluses_front(snode, pvec);
                                            lasta = vec![snode];
                                        }

                                        pvec = vec![];
                                        a = achildren.next();
                                        b = bchildren.next();
                                    }
                                }
                                (Mcodekind::Star, Mcodekind::Star) => {
                                    panic!("The star modifier is under maintainance");
                                }
                                (Mcodekind::Star, _) | (_, Mcodekind::Star) => {
                                    panic!("Minus and Plus buffers do not have matching stars");
                                }
                                _ => {
                                    panic!(
                                    "There are plusses in the minus buffer, or minuses in the plus buffer. {:?} {:?}", ak.get_mcodekind(), bk.get_mcodekind()
                                );
                                }
                            }
                        }
                    }
                    (None, Some(bk)) => match bk.get_snode_ref().unwrap().wrapper.mcodekind {
                        Mcodekind::Plus => {
                            pvec.push((*bk.get_snode_ref().unwrap()).clone());
                            a = None;
                            b = bchildren.next();
                        }
                        _ => {
                            break;
                        }
                    },
                    (Some(_snode), None) => {
                        break;
                    } //means only minuses are left
                    (None, None) => {
                        break;
                    }
                }
            }
            if pvec.len() != 0 {
                //Plus statements exist after
                //the context and need to be attached to the
                //closes context above/before
                lasta
                    .into_iter()
                    .for_each(|x| attach_pluses_back(x, pvec.clone()));
                // attach_pluses_back(lasta.unwrap().get_last_elem_mut(), pvec);
                return Ok(vec![]);
            } else {
                return Ok(lasta);
            }
        }

        // eprintln!("-----------------==");
        // self.plus.print_tree_kinds();
        let v1 = self.minus.into_preorder_mut();
        let v2 = self.plus.into_preorder_mut();
        // // eprintln!("v1 - {:?}\nv2 - {:?}", v1.iter().map(|x| x.getstring()).join(" "), v2.iter().map(|x| x.getstring()).join(" "));
        tagplus_aux(v1, v2)
            .expect("[Error] Error merging plus and minus trees while parsing semantic patch.");
    }

    pub fn getunusedmetavars(&self, bindings: &Vec<MetaVar>) -> Vec<MetaVar> {
        let mut used = vec![];
        let mut f = |x: &Snode| match &x.wrapper.metavar {
            MetaVar::NoMeta => {}
            MetaVar::Exp(info)
            | MetaVar::ExpList(info)
            | MetaVar::Id(info)
            | MetaVar::Lifetime(info)
            | MetaVar::Type(info)
            | MetaVar::Parameter(info)
            | MetaVar::Adt(_, info) => {
                if let Some(mvar) = bindings.iter().find(|x| x.getname() == info.0.varname) {
                    used.push(mvar.clone());
                }
            }
        };

        collecttree(&self.minus, &mut f);
        collecttree(&self.plus, &mut f);
        debugcocci!("Used Metavars:- {:?}", used);
        let unused = bindings
            .iter()
            .filter(|x| !used.contains(x))
            .map(|x| x.clone())
            .collect_vec();
        return unused;
    }

    pub fn insert_dots(&mut self, dots: &Vec<Dots>, pno: usize, mno: usize) {
        for dot in dots {
            if !insert_dots(&mut self.minus, dot, mno) {
                panic!("Cannot insert dot at position {dot:?} and offset {mno} in minus buffer.");
            }
            if !insert_dots(&mut self.plus, dot, pno) {
                panic!("Cannot insert dot at position {dot:?} and offset {pno} in plus buffer.");
            }
        }
    }
}

// // Gives ((a...b)...c)
// // This is important for process_dots_plus
fn group_dots_and_rev(snode: &Snode) -> Snode {
    if snode.children.is_empty() {
        return snode.clone();
    }

    let rchildren = snode.children.iter().rev();
    let mut nchidlren: Vec<Snode> = vec![];
    let mut prev: Option<Snode> = None; //unwrap because the list is not empty
    let mut prev_dot: Option<Snode> = None;

    for child in rchildren {
        let child = group_dots_and_rev(child);
        match (prev_dot.is_some(), prev.is_some(), child.dot_data.is_dots()) {
            (true, true, true) => {
                //b  ...       a      ...
                //  ^prev_dot  ^ prev ^child
                let dotpos = child.get_pos();
                let mut dots = Snode::make_dots(child.wrapper.mcodekind, dotpos);
                dots.children = vec![prev_dot.unwrap()];
                prev_dot = Some(dots);
                prev = None;
            }
            (true, true, false) => {
                // ...        b        c
                // ^prev_dots ^prev    ^child
                nchidlren.push(prev_dot.unwrap());
                prev = Some(child);
                prev_dot = None;
            }
            (true, false, true) => {
                // ... x ...
                //not possible
                panic!("Not possible")
            }
            (true, false, false) => {
                // ... x c
                prev_dot.as_mut().unwrap().children.push(child.clone());
                prev = Some(child);
            }
            (false, true, true) => {
                //b ...
                let dotpos = child.get_pos();
                let mut dots = Snode::make_dots(child.wrapper.mcodekind, dotpos);
                dots.children = vec![prev.unwrap()];
                prev = None;
                prev_dot = Some(dots);
            }
            (false, true, false) => {
                // a b c
                nchidlren.push(prev.unwrap());
                prev = Some(child);
                prev_dot = None;
            }
            (false, false, true) => {
                // x x ...
                //starts with ...
                let dotpos = child.get_pos();
                let mut dots = Snode::make_dots(child.wrapper.mcodekind, dotpos);
                dots.children = vec![Snode::make_fake(
                    crate::parsing_cocci::ast0::FakeData::DotChildFake,
                )];
                prev = None;
                prev_dot = Some(dots);
            }
            (false, false, false) => {
                //x x b
                //start
                prev = Some(child);
                prev_dot = None;
            }
        }
    }

    match (prev_dot.is_some(), prev.is_some()) {
        (true, true) => {
            //... a
            nchidlren.push(prev_dot.unwrap());
        }
        (true, false) => {
            //ends with ...
            let mut dot = prev_dot.unwrap();
            dot.children.push(Snode::make_fake(
                crate::parsing_cocci::ast0::FakeData::DotChildFake,
            ));
            nchidlren.push(dot);
        }
        (false, true) => {
            //a b
            nchidlren.push(prev.unwrap());
        }
        (false, false) => {
            //x
            panic!("Not possibe")
        }
    }

    let mut snode = snode.clone_without_children();
    snode.children = nchidlren;
    return snode;
}

// fn group_dots(snode: &Snode) -> Snode {
//     if snode.children.is_empty() {
//         return snode.clone();
//     }

//     let mut nchildren: Vec<Snode> = Vec::new();
//     let mut prev: Option<Snode> = None;          // last normal child we saw
//     let mut dot_stack: Vec<Snode> = Vec::new();  // stack of open dots groups (right-assoc)
//     let mut expecting_right = false;             // true iff the top dots is waiting for its right child

//     for ch in snode.children.iter() {
//         let child = group_dots(ch);

//         if child.dot_data.is_dots() {
//             if let Some(left) = prev.take() {
//                 // Start a new dots group anchored on the left item we just saw.
//                 let cpos = child.get_pos();
//                 let mut d = Snode::make_dots(child.wrapper.mcodekind, cpos);
//                 d.children = vec![left];
//                 dot_stack.push(d);
//                 expecting_right = true;
//             } else if dot_stack.is_empty() {
//                 // Starts with "..."
//                 let cpos = child.get_pos();
//                 let mut d = Snode::make_dots(child.wrapper.mcodekind, cpos);
//                 d.children = vec![Snode::make_fake(
//                     crate::parsing_cocci::ast0::FakeData::DotChildFake,
//                 )];
//                 dot_stack.push(d);
//                 expecting_right = true;
//             } else {
//                 // "... x ..." (two dots with nothing between) is not possible in this grammar
//                 panic!("Not possible");
//             }
//         } else {
//             if dot_stack.is_empty() {
//                 // No active dots run: flush previous plain child (if any).
//                 if let Some(p) = prev.replace(child.clone()) {
//                     nchildren.push(p);
//                 }
//             } else if expecting_right {
//                 // Fill the right side of the top-most dots group.
//                 dot_stack.last_mut().unwrap().children.push(child.clone());
//                 prev = Some(child);
//                 expecting_right = false;
//             } else {
//                 // We already filled the right side; seeing another plain child closes the dots run.
//                 let mut acc = dot_stack.pop().unwrap();      // fold stack: inner joins into outer
//                 while let Some(mut outer) = dot_stack.pop() {
//                     outer.children.push(acc);
//                     acc = outer;
//                 }
//                 nchildren.push(acc);
//                 prev = Some(child);
//             }
//         }
//     }

//     // End-of-sequence handling
//     if dot_stack.is_empty() {
//         if let Some(p) = prev {
//             nchildren.push(p);
//         } else {
//             panic!("Not possible");
//         }
//     } else {
//         if expecting_right {
//             // Ends with "..."
//             dot_stack
//                 .last_mut()
//                 .unwrap()
//                 .children
//                 .push(Snode::make_fake(
//                     crate::parsing_cocci::ast0::FakeData::DotChildFake,
//                 ));
//         }
//         let mut acc = dot_stack.pop().unwrap();
//         while let Some(mut outer) = dot_stack.pop() {
//             outer.children.push(acc);
//             acc = outer;
//         }
//         nchildren.push(acc);
//     }

//     let mut out = snode.clone_without_children();
//     out.children = nchildren;
//     out
// }


pub fn handlemods(block: &Vec<&str>) -> (String, String) {
    let mut plusbuf = String::new();
    let mut minusbuf = String::new();

    for line in block {
        if line.starts_with(PLUS_MOD_START) {
            plusbuf.push_str(line);
            plusbuf.push('\n');
            let to_add_line = (line.len() - (PLUS_MOD_START.len() + PLUS_MOD_END.len())).saturating_sub(2);
            // println!("plus {}, {}", line, to_add_line);

            minusbuf.push_str("//");
            minusbuf.push_str(&"*".repeat(to_add_line)); //to make the indices match up for both the buffers
            minusbuf.push('\n');
        } else if line.starts_with(MINUS_MOD_START) {
            minusbuf.push_str(line);
            minusbuf.push('\n');
            let to_add_line = (line.len() - (MINUS_MOD_START.len() + MINUS_MOD_END.len())).saturating_sub(2);
            // println!("minus {}, {}", line, to_add_line);

            plusbuf.push_str("//");
            plusbuf.push_str(&"*".repeat(to_add_line)); //to make the indices match up for both the buffers
            plusbuf.push('\n');
        } else if line.trim() == "-..." {
            minusbuf.push_str(line);
            minusbuf.push('\n');

            plusbuf.push_str("//");
            plusbuf.push_str(&"*".repeat(2)); //to make the indices match up for both the buffers
            plusbuf.push('\n');
        } else {
            plusbuf.push_str(line);
            plusbuf.push('\n');

            minusbuf.push_str(line);
            minusbuf.push('\n');
        }
    }
    return (plusbuf, minusbuf);
}

// For plusses which are present just around a ...
// So they need to be attached to something real
fn process_dots_plus(snode: &mut Snode) {
    if snode.children.is_empty() {
        return;
    }

    if snode.dot_data.is_dots(){
        if snode.wrapper.mcodekind.has_pluses() {
            let pluses = snode.wrapper.mcodekind.getpluses();
            attach_pluses_back(&mut snode.children[0], pluses.0);
            attach_pluses_front(&mut snode.children[1], pluses.1);
            // snode.children[1].wrapper.mcodekind.push_pluses_front(pluses.1);
        }
    }

    for snode in &mut snode.children {
        process_dots_plus(snode)
    }
}

fn get_body(snode: &mut Snode) {
    let stmtlist = &mut snode.children[3];
    let _bef = stmtlist.children.remove(0);
    let _aft = stmtlist.children.remove(stmtlist.children.len() - 1);
}

fn parse_patch_from_snode(
    pnode: Snode,
    mnode: Snode,
    metavars: &Vec<MetaVar>,
    hastype: bool,
) -> (Patch, Vec<(MetavarName, usize)>) {
    let mut patch = Patch {
        plus: pnode,
        minus: mnode,
    };

    patch.setmetavars(metavars);
    // patch.fix_arglist_mvars();
    // patch.remove_comments(); // Keep this before get_body else, it will mess it up
    // patch.minus.print_tree_kinds();

    get_body(&mut patch.minus);
    get_body(&mut patch.plus);
    // patch.minus.print_tree_kinds();
    // patch.plus.print_tree_kinds();
    patch.replace_mod_comments();
    patch.striplet(hastype);
    // patch.minus.print_tree_kinds();
    // patch.plus.print_tree_kinds();
    // patch.remove_comma_around_exprlist_mvar();
    patch.tag_plus();
    // dont move this up
    patch.remove_fake_mods();

    let freevars = patch.get_freevars(metavars);
    // patch.minus.print_tree_kinds();
    // eprintln!("patch tagplus minus - {}", patch.minus.getstring());

    // eprintln!("Before dots grouping");
    patch.process_dots();
    // patch.minus.print_tree_kinds();
    // patch.plus.print_tree_kinds();
    // eprintln!("===================================\nMINUS");
    // patch.minus.print_tree_kinds();
    // eprintln!("============PLUS");
    // patch.plus.print_tree_kinds();
    // patch.minus.print_tree_kinds();
    (patch, freevars)
}

// Only for continuous code without
// disjunctions
fn wrap_code(currrulename: &str, codebuf: &str, blanks: usize, istype: bool, suf: &str) -> (String, usize) {
    let mut newcode = String::new();
    newcode.push_str(format!("fn {currrulename}_{suf}() {{\n").as_str());

    newcode.push_str(&"\n".repeat(blanks));

    let mut pno = 9 + suf.len() + currrulename.len() + blanks;

    if istype {
        let pbufmod = if codebuf.trim() != "" {
            pno += 15;
            format!("let COCCIVAR: \n{}\n;", codebuf)
        } else {
            String::new()
        };

        newcode.push_str(&pbufmod);
    } else {
        newcode.push_str(codebuf);
    }

    newcode.push_str("}");

    (newcode, pno)
}

fn set_mods(node: &mut Snode, minuses: Vec<ModRange>, pluses: Vec<ModRange>) {
    // eprintln!("mods - {:?}", minuses);
    let set_mods = &mut |node: &mut Snode, _| {
        if node.children.len() == 0 || node.isexprlist() {
            if minuses.iter().any(|(x, y)| range_in(node.get_pos(), (*x, *y))) {
                node.wrapper.setmodkind(Modkind::Minus);
                debugcocci!("Setting modkind MINUS to {}", node.getstring())
            }

            if pluses.iter().any(|(x, y)| range_in(node.get_pos(), (*x, *y))) {
                node.wrapper.setmodkind(Modkind::Plus);
                debugcocci!("Setting modkind PLUS to {}", node.getstring())
            }
        }
    };

    worksnode(node, (), set_mods);
}

fn group_unanchored_elems(snode: &mut Snode, unanchored_elems: &[(usize, usize)]) {
    // Do outer ranges first. This makes nested unanchored elems work:
    // after the outer fake node is inserted, the inner range will be found inside it.
    let mut ranges = unanchored_elems.to_vec();
    ranges.sort_by(|a, b| {
        let alen = a.1.saturating_sub(a.0);
        let blen = b.1.saturating_sub(b.0);

        blen.cmp(&alen).then_with(|| a.0.cmp(&b.0))
    });

    for range in ranges {
        if !group_one_unanchored_elem(snode, range) {
            panic!(
                "Could not group unanchored elem at range {:?}",
                range
            );
        }
    }
}

fn group_one_unanchored_elem(node: &mut Snode, range: (usize, usize)) -> bool {
    let (start, end) = range;

    if node.children.is_empty() {
        return false;
    }

    let overlaps = |child: &Snode| {
        let (cstart, cend) = child.get_pos();

        cstart < end && start < cend
    };

    let inside = |child: &Snode| {
        let (cstart, cend) = child.get_pos();
        
        range_in((cstart, cend), (start, end))
    };

    let mut first_inside: Option<usize> = None;
    let mut last_inside: Option<usize> = None;
    let mut has_partial_overlap = false;

    for (i, child) in node.children.iter().enumerate() {
        if !overlaps(child) {
            continue;
        }

        if inside(child) {
            if first_inside.is_none() {
                first_inside = Some(i);
            }
            last_inside = Some(i);
        } else {
            has_partial_overlap = true;
        }
    }

    // If this node has a clean consecutive list of children inside the range,
    // this is the level where the fake unanchored node should be inserted.
    if let (Some(first), Some(last)) = (first_inside, last_inside) {
        if !has_partial_overlap {
            let grouped_children = node.children.drain(first..=last).collect_vec();

            let mut unanchored = Snode::make_fake(FakeData::UnanchoredElem);
            unanchored.wrapper.set_pos_to_children(&grouped_children);

            unanchored.children = grouped_children;
            node.children.insert(first, unanchored);

            return true;
        }
    }

    // Otherwise, the range is inside one of the partially-overlapping children.
    for child in node.children.iter_mut() {
        let (cstart, cend) = child.get_pos();

        if cstart < end && start < cend {
            if group_one_unanchored_elem(child, range) {
                return true;
            }
        }
    }

    false
}

fn buildrule(
    currrulename: &str,
    currdepends: Dep,
    mut metavars: Vec<MetaVar>, //mutable because unused metavars are removed
    _blanks: usize,
    pbody: PatchBody,
    nbody: PatchBody,
    _lastruleline: usize,
    ruletype: RuleType,
) -> Rule {
    match ruletype {
        RuleType::Script | RuleType::Initialize | RuleType::Finalize => {
            let script: String = pbody.into();
            let nscript: String = nbody.into();
            assert_eq!(
                script, nscript,
                "The plus and minus of the script should be equal :/"
            );
            return Rule {
                name: currrulename.to_string(),
                dependson: currdepends,
                metavars: metavars,
                unusedmetavars: vec![],
                body: RuleBody::PythonBody(script),
                freevars: vec![],
                usedafter: vec![],
                usedrules: vec![],
                ruletype,
                ctl: GenericCtl::True,
            };
        }
        RuleType::Normal | RuleType::Type => {
            // we can check either ppatch or npatch
            // They should have a simillar structureS
            // Mod mixed with Disj

            // Here I have expanded the single Disjuntion Branch into a list of
            // Strings along with some disjunction information and others which can
            // be parsed by RA. These strings already have their mod operator converted
            // to comments. So when we call wrap_root, the mods will be assigned.
            // But here the mods still havent been distinguished. We dont have the plus/minus
            // snodes yet.
            let pdj: DisjBranch = pbody.into();
            let mut p_patch = pdj.1;
            let ndj: DisjBranch = nbody.into();
            let mut n_patch = ndj.1;

            debugcocci!("Minus Patch - {:#?}\n Plus Patch - {:#?}", n_patch, p_patch);

            let expanded = expand_disj((&mut None, &mut p_patch), &mut 0); // The None is just dummy
            debugcocci!("After expanding *Plus* Patch all the possible({}) disj paths are - {:#?}.", expanded.len(), expanded);

            // Foe each string in the expanded nodes we go through them converting them to snodes, setting dots and mods
            let p_snodes = 
                expanded
                .into_iter()
                .map(|(raw, mut oinfo)| {
                    let (wrapped, ono) = wrap_code(currrulename, &raw, 0, ruletype == RuleType::Type, "plus");
                    let mut snode = wrap_root(&wrapped)
                        .expect("[INTERNAL ERROR] Malformed Semantic patch during disjunction expansion");

                    // For the extra spaces that were added after wrap_code
                    oinfo.update_all(ono, 0);
                    oinfo.dots.iter().for_each(|d| {
                        debugcocci!("Dot insertion initiated for {:?}.", d);
                        if !insert_dots(&mut snode, d, 0) {
                            eprintln!("[INTERNAL ERROR] Could not insert Dot in the plus patch at position {d:?} and node {snode:?}");
                        };
                    });
                    set_mods(&mut snode, oinfo.minuses, oinfo.pluses);
                    group_unanchored_elems(&mut snode, &oinfo.unanchored);
                    debugcocci!("After setting mods.",);
                    debugcocci!("{:?}", snode.print_tree_kinds());
                    (snode, oinfo.dinfo)}
                ).collect_vec();
            
            debugcocci!("Resolving Plus snodes",);
            let psnode = resolve_snodes(p_snodes);
            debugcocci!("After merging of the Plus snodes we get - {}", psnode.getstring());
            debugcocci!("Tree - {:?}", psnode.print_tree_kinds());

            let expanded = expand_disj((&mut None, &mut n_patch), &mut 0); // The None is just dummy
            debugcocci!("After expanding *Minus* Patch all the possible({}) disj paths are - {:#?}.", expanded.len(), expanded);
            let n_snodes = expanded.into_iter()
                .map(|(raw, mut oinfo)| {
                    // eprintln!("nsoinfo - {:?}", oinfo);
                    // wraps in fn
                    let (wrapped, ono) = wrap_code(currrulename, &raw, 0, ruletype == RuleType::Type, "minus");
                    // dprintln!("jail - {wrapped:?}");
                    let mut snode = wrap_root(&wrapped)
                        .expect("[INTERNAL ERROR] Malformed Semantic patch during disjunction expansion");
                    oinfo.update_all(ono, 0);
                    // dprintln!("oinfo {oinfo:?}");
                    // panic!("{}", snode.getstring());
                    oinfo.dots.iter().for_each(|d| {
                        debugcocci!("Dot insertion initiated.",);
                        if !insert_dots(&mut snode, d, 0) {
                            panic!("[INTERNAL ERROR] Could not insert Dot in the minus patch at position {d:?} and node {snode:?}");
                        }
                    });
                    set_mods(&mut snode, oinfo.minuses, oinfo.pluses);
                    debugcocci!("After setting mods.",);
                    debugcocci!("{:?}", snode.print_tree_kinds());
                    // eprintln!("nsnode - {}", snode.getstring());
                    (snode, oinfo.dinfo)}).collect_vec();
            // eprintln!("nsnodes - {:?}", n_snodes);
            let nsnode = resolve_snodes(n_snodes);
            debugcocci!("After merging of the Minus snodes we get - {}{:?}", nsnode.getstring(), nsnode.print_tree_kinds());
            
            let (patch, freevars) =
                parse_patch_from_snode(psnode, nsnode, &metavars, ruletype == RuleType::Type);
            debugcocci!("After assimillating the two trees we get - {} {:?}", patch.minus.getstring(), patch.minus.print_tree_kinds());
            // eprintln!("assimilated node - {}", patch.minus.getstring());
            // patch.minus.print_tree_kinds();
            let unused_mvars = patch.getunusedmetavars(&metavars);

            for metavar in &unused_mvars {
                eprintln!(
                    "Warning: Unused metavariable {}.{}",
                    metavar.getrulename(),
                    metavar.getname()
                );
                if let Some(index) = metavars.iter().position(|x| x.getname() == metavar.getname()) {
                    //All this will be optimised when using hashsets
                    metavars.remove(index);
                }
            }

            // for metavar in &metavars {
            //     if metavar.getrulename() == currrulename {
            //         debugcocci!("Freevar found- {:?}", metavar);
            //         freevars.push(metavar.clone());
            //     }
            // }

            let ctl = make_ctl_simple(&get_stmtlist(&patch.minus), false, &freevars);
            // eprintln!("CTL - {}", ctl);
            // panic!();

            return Rule {
                name: String::from(currrulename),
                dependson: currdepends,
                metavars: metavars,
                unusedmetavars: unused_mvars,
                body: RuleBody::PatchBody(patch),
                freevars: vec![],
                usedafter: vec![],
                usedrules: vec![],
                ruletype: ruletype,
                ctl: ctl,
            };
        }
    }
}

/// Gets the stmtlist for the collapsed tree
fn get_stmtlist<'a>(snode: &'a Snode) -> &'a Snode {
    &snode.children[3]
}

fn parse_metavars(
    rules: &Vec<Rule>,
    rulename: &str,
    metavars: &Vec<(&str, Vec<(&str, &str, &str)>)>,
) -> (Vec<MetaVar>, bool) {
    fn makemetavar(
        rules: &Vec<Rule>,
        rulename: &str,
        parent_rule: &str,
        mvar: &str,
        mtype: &MetavarType,
        alias: &str
    ) -> MetaVar {
        if parent_rule.is_empty() {
            return MetaVar::new(rulename, mvar, alias,mtype, false,);
        } else {
            let parent_rule = rules
                .iter()
                .find(|x| x.name == parent_rule)
                .expect("Invalid inherited Metavar rule");
            let varname = mvar;
            if let Some(mvar) = parent_rule.metavars.iter().find(|x| x.getname() == varname) {
                if let Some(_minfo) = parent_rule.unusedmetavars.iter().find(|x| x.getname() == varname) {
                    panic!("Cannot inherit unused metavars")
                }
                debugcocci!("Added Metavar {}.{}", mvar.getrulename(), mvar.getname());
                let mut inhertedvar = mvar.makeinherited();
                inhertedvar.change_alias(alias);
                return inhertedvar;
            } else if parent_rule.ruletype.is_script() {
                return MetaVar::new(&parent_rule.name, mvar, alias, &MetavarType::Expression, true);
            } else {
                panic!("No metavariable in {} rule {}", varname, parent_rule.name);
            }
        }
    }

    let mut all_mvars: Vec<MetaVar> = vec![];
    let mut has_adt_types = false;

    for (mtype, mvars) in metavars {
        let ty = MetavarType::build(mtype);
        if ty.is_adt() {
            has_adt_types = true;
        }

        for (prule, mvar, alias) in mvars {
            // todo!("do something about prule");
            let mvar = mvar.trim().to_string();
            if !all_mvars.iter().any(|x| x.getname() == mvar) {
                all_mvars.push(makemetavar(rules, rulename, prule, &mvar, &ty, alias));
            }
        }

        // match *mtype {
        //     "expression" => mvars.iter().map(|mvar|  MetaVar::Exp(format!("{}.{}", rulename, mvar), KeepBinding::UNITARY, true)).collect_vec(),
        //     "identifier" => mvars.iter().map(|mvar|  MetaVar::Id(format!("{}.{}", rulename, mvar))).collect_vec(),
        //     "type" => mvars.iter().map(|mvar|  MetaVar::Type(format!("{}.{}", rulename, mvar))).collect_vec(),
        //     "lifetime" => mvars.iter().map(|mvar|  MetaVar::Lifetime(format!("{}.{}", rulename, mvar))).collect_vec(),
        //     "Parameter" => mvars.iter().map(|mvar|  MetaVar::Parameter(format!("{}.{}", rulename, mvar))).collect_vec(),
        //     adt => mvars.iter().map(|mvar|  MetaVar::Adt(format!("{}.{}", rulename, mvar))).collect_vec(),
        // }
    }

    (all_mvars, has_adt_types)
}

/// Converts mods to comments to make
/// it parsable
fn replace_mods(contents: &str) -> String {
    let mut new_buf = String::new();
    let mut inscript = false;
    let scriptdef = Regex::new(r"^\s*@(\w+)\s+script@\s*$").unwrap();
    let normaldef = Regex::new(r"^@(\w+)@$").unwrap();

    for line in contents.lines() {
        if scriptdef.is_match(line) {
            inscript = true;
        } else if normaldef.is_match(line) {
            inscript = false
        }
        if !inscript {
            match line.chars().next() {
                Some('+') if line[1..].trim().len() == 1 =>{
                    // Only one char like +( or +a
                    // we add an extra space because when mods will be replaced in minus buff the minimum commane length
                    // we can put is 2
                    new_buf.push_str(&format!("{} {}{}\n", PLUS_MOD_START, &line[1..], PLUS_MOD_END))
                }
                Some('+') => {
                    new_buf.push_str(&format!("{}{}{}\n", PLUS_MOD_START, &line[1..], PLUS_MOD_END))
                }
                Some('-') if line[1..].trim().eq("...") => {
                    //checks for -...
                    new_buf.push_str("-...\n");
                }
                Some('-') if line[1..].trim().len() == 1 => {
                    new_buf.push_str(&format!("{} {}{}\n", MINUS_MOD_START, &line[1..], MINUS_MOD_END))
                }
                Some('-') => {
                    new_buf.push_str(&format!("{}{}{}\n", MINUS_MOD_START, &line[1..], MINUS_MOD_END))
                }
                Some('*') => {
                    new_buf.push_str(&format!("{}{}{}\n", MINUS_MOD_START, &line[1..], MINUS_MOD_END))
                }
                Some(_) => new_buf.push_str(&format!("{line}\n")),
                None => new_buf.push('\n'),
            }
        }
    }
    return new_buf;
}

fn preprocess(s: &str) -> String {
    let mut st = String::new();
    let lines = s.lines().collect_vec();
    let nlines = lines.len();

    for lineno in 0..nlines {
        if lines[lineno].starts_with("(") && lines[lineno + 1].starts_with("(") {
            st.push_str("(\n");
            st.push('\n');
        } else if lineno < nlines - 1 && lines[lineno].starts_with(")") && lines[lineno].starts_with(")") {
            st.push_str(")\n");
            st.push('\n');
        } else {
            st.push_str(lines[lineno]);
            st.push('\n');
        }
    }
    return st;
}

pub fn remove_line_comments(input: &str) -> String {
    let mut output = String::new();

    for line in input.lines() {
        if let Some(pos) = line.find("//") {
            if pos == 0 {
                continue
            }
            output.push_str(&line[..pos]);
        } else {
            output.push_str(line);
        }

        output.push('\n');
    }

    output
}

// fn parse_simple(contents: &str) -> Result<Snode, String> {}
pub fn process_cocci(contents: &str) -> (Vec<Rule>, bool, bool, bool) {
    let contents = &preprocess(contents);
    let contents = remove_line_comments(contents);
    let contents = &replace_mods(&contents);
    let (plusbuf, minusbuf) = handlemods(&contents.lines().collect_vec());
    // println!("{}", plusbuf);
    // println!("{}", minusbuf);
    // panic!();

    let lexer = CocciLexer::new(&plusbuf);

    #[cfg(debug_assertions)]
    let lexer = lexer.inspect(|x| eprintln!("{:?}", x));
    let mut prules = smpl_grammar::SPatchParser::new()
        .parse(&plusbuf, lexer)
        .expect("ERROR HANDLING NOT IMPLEMENTED");

    let lexer = CocciLexer::new(&minusbuf);
    #[cfg(debug_assertions)]
    let lexer = lexer.inspect(|x| eprintln!("{:?}", x));
    let mut nrules = smpl_grammar::SPatchParser::new()
        .parse(&minusbuf, lexer)
        .expect("ERROR HANDLING NOT IMPLEMENTED");

    assert_eq!(prules.len(), nrules.len());
    let mut rules = vec![];
    let mut hastypes = false;
    let mut hasscripts = false;

    //ONLY LEXING HAS BEEN DONE AS OF NOW
    for _ in 0..prules.len() {
        let prule = prules.remove(0);
        let nrule = nrules.remove(0);

        // Some extra work is done as the header is parsed twice
        // Blame my shortsightedness ugh
        let (_, _, pbody, _, _) = prule;
        let (rulename, metavars, nbody, ruletype, patch_offset) = nrule;
        debugcocci!("Processing rule {}", rulename);
        //For a given rule this should be the same
        let (metavars, has_adt_types) = parse_metavars(&rules, rulename, &metavars);
        hastypes |= has_adt_types;
        let ruletype = RuleType::from(ruletype);
        hasscripts |= ruletype.is_script();

        let newrule = buildrule(
            rulename,
            Dep::None,
            metavars,
            patch_offset,
            pbody,
            nbody,
            0,
            ruletype,
        );

        rules.iter_mut().for_each(|x| {
            newrule.metavars.iter().for_each(|newmeta| {
                if let Some(mvar) = x
                    .usedafter
                    .iter()
                    .find(|meta| meta.getminfo().0.varname == newmeta.getminfo().0.varname)
                {
                    assert_eq!(
                        mvar.gettype(),
                        newmeta.gettype(),
                        "Types do not match in inherited and declared metavariables."
                    );
                } else {
                    if !x.usedrules.contains(&newmeta.getminfo().0.rulename) {
                        x.usedrules.push(newmeta.getrulename().to_string());
                    }
                    x.usedafter.push(newmeta.clone());
                    debugcocci!("Set usedafter for Rule {} to {:?}", x.name, x.usedafter);
                }
            })
        });

        rules.push(newrule);
    }
    (rules, hastypes, false, hasscripts)
}
