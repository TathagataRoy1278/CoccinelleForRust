// SPDX-License-Identifier: GPL-2.0

use std::fmt::{Debug, Display};
use std::fs;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use itertools::{izip, Itertools};
use ra_parser::SyntaxKind;
use ra_syntax::{SyntaxElement, SyntaxNode};
use std::io::Write;
use tempfile::NamedTempFile;
use SyntaxKind::*;

use crate::commons::info::{self, ParseInfo};
use crate::commons::util::get_rcode;

pub struct Rcode(pub Vec<Rnode>);

impl Rcode {
    pub fn getstring(&self) -> String {
        get_rcode(self)
    }

    pub fn getunformatted(&self) -> String {
        self.0.iter().fold(String::new(), |mut acc, rnode| {
            acc.push_str(&rnode.getunformatted());
            acc
        })
    }

    pub fn writetotmpnamedfile(&self, randfile: &str) {
        let data = self.getstring();
        fs::write(randfile, data.as_bytes()).expect("The project directory must be writable by cfr");
        //write!(randfile, "{}", &data).expect("The project directory must be writable by cfr.");
    }

    pub fn writeunformatted(&self, randfile: &NamedTempFile) {
        let data = self.getunformatted();
        randfile
            .as_file()
            .write_all(data.as_bytes())
            .expect("The project directory must be writable by cfr");
        //write!(randfile, "{}", &data).expect("The project directory must be writable by cfr.");
    }
}

impl PartialEq for Rcode {
    fn eq(&self, other: &Self) -> bool {
        for (a, b) in izip!(self.0.iter(), other.0.iter()) {
            if a != b {
                return false;
            }
        }
        true
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Danger {
    DangerStart,
    DangerEnd,
    Danger,
    NoDanger,
}

#[derive(Eq, PartialEq, Clone)]
pub enum RnodeFakeData {
    NoFake,
    PyString(String),
}

#[derive(Eq, PartialEq, Clone)]
pub struct Wrap {
    pub fake_data: RnodeFakeData,
    pub info: info::ParseInfo,
    pub index: usize,
    //cocci_tag: Option<Vec<Mcodekind>>,
    danger: Danger,
    pub wspaces: (String, String),
    pub isremoved: bool,
    pub plussed: (Vec<Rnode>, Vec<Rnode>),
    pub(crate) exp_ty: Option<String>,
}

impl Hash for Wrap {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.info.hash(state);
        self.index.hash(state);
        self.danger.hash(state);
        self.wspaces.hash(state);
        self.plussed.hash(state)
    }
}

impl Wrap {
    pub fn new(
        info: info::ParseInfo,
        index: usize,
        //cocci_tag: Option<Vec<Mcodekind>>,
        danger: Danger,
    ) -> Wrap {
        Wrap {
            fake_data: RnodeFakeData::NoFake,
            info: info,
            index: index,
            //cocci_tag: cocci_tag,
            danger: danger,
            wspaces: (String::new(), String::new()),
            isremoved: false,
            plussed: (vec![], vec![]),
            exp_ty: None,
        }
    }

    pub fn set_pos_to_children(&mut self, children: &Vec<Rnode>) {
        let f = &children[0].wrapper.info;
        let l = &children[children.len() - 1].wrapper.info;
        self.info.sline = f.sline;
        self.info.eline = l.eline;
        self.info.charstart = f.charstart;
        self.info.charend = l.charend;
    }

    pub fn set_type(&mut self, ty: Option<String>) {
        self.exp_ty = ty;
    }

    pub fn get_type(&self) -> Option<&String> {
        return self.exp_ty.as_ref();
    }

    pub fn make_fake(fake_data: RnodeFakeData) -> Wrap {
        let wp = (String::from(" "), String::from(""));
        Wrap {
            fake_data: fake_data,
            info: info::ParseInfo::new(String::new(), 0, 0, 0, 0, 0, String::new()),
            index: 0,
            //cocci_tag: None,
            danger: Danger::NoDanger,
            wspaces: wp,
            isremoved: false,
            plussed: (vec![], vec![]),
            exp_ty: None,
        }
    }

    pub fn dummy(nc: usize) -> Wrap {
        let wp = if nc == 0 {
            (String::from(" "), String::from(""))
        } else {
            (String::new(), String::new())
        };
        Wrap {
            fake_data: RnodeFakeData::NoFake,
            info: info::ParseInfo::new(String::new(), 0, 0, 0, 0, 0, String::new()),
            index: 0,
            //cocci_tag: None,
            danger: Danger::NoDanger,
            wspaces: wp,
            isremoved: false,
            plussed: (vec![], vec![]),
            exp_ty: None,
        }
    }
}

#[derive(Hash, Clone)]
pub struct Rnode {
    pub wrapper: Wrap,
    pub astnode: Option<SyntaxElement>, //Not SyntaxNode because we need to take
    kind: Vec<SyntaxKind>,
    //care of the whitespaces
    pub children: Vec<Rnode>,
}

impl Display for Rnode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.getstring())
    }
}

impl PartialEq for Rnode {
    fn eq(&self, other: &Self) -> bool {
        other.equals(self)
    }
}
impl Eq for Rnode {}

impl<'a> Rnode {
    pub fn new(
        wrapper: Wrap,
        astnode: Option<SyntaxElement>,
        kind: Vec<SyntaxKind>,
        children: Vec<Rnode>,
    ) -> Rnode {
        return Rnode {
            wrapper,
            astnode,
            kind,
            children,
        };
    }

    pub fn make_fake(fake_data: RnodeFakeData) -> Rnode {
        return Rnode {
            wrapper: Wrap::make_fake(fake_data),
            astnode: None,
            kind: vec![],
            children: vec![],
        };
    }

    pub fn astnode(&self) -> Option<&SyntaxNode> {
        return self.astnode.as_ref().and_then(|x| x.as_node());
    }

    // Since this function is only called for STMT_LIST and { } ( ) and [ ]
    // it increases one index from the front because the first index removed
    // should not be the ( or { . The last one does not matter because the last
    // index is not considered in the substring to be removed.
    pub fn get_pos_from_children(&self) -> ParseInfo {
        fn aux_start(node: &Rnode) -> usize {
            if node.children.len() == 0 {
                return node.wrapper.info.charstart;
            } else {
                return aux_start(&node.children[0]);
            }
        }

        fn aux_end(node: &Rnode) -> usize {
            if node.children.len() == 0 {
                return node.wrapper.info.charend;
            } else {
                return aux_start(&node.children[node.children.len() - 1]);
            }
        }

        return ParseInfo::new(
            String::new(),
            aux_start(self)+1,// for the +1, see above comment
            aux_end(self),
            0,
            0,
            0,
            String::new(),
        );
    }

    pub fn set_pos_from_children(&mut self) {
        fn aux(node: &mut Rnode) {
            node.children.iter_mut().for_each(|node| aux(node));
            if node.children.len() != 0 {
                node.wrapper.set_pos_to_children(&node.children);
            }
        }

        aux(self)
    }

    pub fn totoken(&self) -> String {
        match &self.wrapper.fake_data {
            RnodeFakeData::NoFake => self.astnode.as_ref().unwrap().to_string(),
            RnodeFakeData::PyString(valstring) => return valstring.to_string(),
        }
    }

    pub fn kinds(&'a self) -> &'a Vec<SyntaxKind> {
        &self.kind
    }

    pub fn has_kind(&self, kind: &SyntaxKind) -> bool {
        self.kind.contains(kind)
    }

    pub fn has_kinds(&self, kinds: &Vec<SyntaxKind>) -> bool {
        self.kinds().ends_with(kinds)
    }

    pub fn set_kinds(&mut self, kinds: Vec<SyntaxKind>) {
        self.kind = kinds;
    }

    // pub fn unwrap(&self) -> (Vec<SyntaxKind>, &[Rnode]) {
    //     (self.kinds(), &self.children[..])
    // }

    fn print_tree_aux(&self, pref: &String) {
        println!(
            "{}{:?}: {:?}-{:?} {:?}",
            pref,
            self.kinds(),
            self.wrapper.info.charstart,
            self.wrapper.info.charend,
            if self.astnode.is_some() {
                self.getstring().trim().to_string()
            } else {
                ">node<".to_string()
            }
        );
        let mut newbuf = String::from(pref);
        newbuf.push_str(&String::from("--"));
        for child in &self.children {
            child.print_tree_aux(&newbuf)
        }
    }

    pub fn print_tree(&self) {
        //stticly debug function
        self.print_tree_aux(&String::from("--"));
    }

    pub fn getstring(&self) -> String {
        // // eprintln!("{:?} {:?}\n", self.kind(), self.wrapper.plussed);
        let mut data = String::new();

        //pluses before current node
        for plusbef in &self.wrapper.plussed.0 {
            let dat = plusbef.getstring();
            // dat = remexspaces(dat);
            data.push_str(&dat);
            data.push(' ');
        }

        // Spaces before the node
        if self.wrapper.wspaces.0.contains("/*COCCIVAR*/") {
            data.push_str("");
        } else {
            if !self.wrapper.isremoved {
                data.push_str(&format!("{}", self.wrapper.wspaces.0));
            }
        }

        //Main node
        if self.children.len() == 0 && !self.wrapper.isremoved {
            data.push_str(&format!("{}", self.totoken()));
        } else {
            for i in &self.children {
                data.push_str(&i.getstring());
            }
        }

        // Spaces after the node
        if !self.wrapper.isremoved {
            data.push_str(&format!("{}", self.wrapper.wspaces.1));
        }

        //plusses after current node
        for plusaft in &self.wrapper.plussed.1 {
            let dat = plusaft.getstring();
            // dat = remexspaces(dat);
            data.push_str(&dat);
        }

        return data;
    }

    pub fn getunformatted(&self) -> String {
        // Note
        // All consecutive pluses are printed in one line
        // seperated by only spaces

        let mut data = String::new();

        // Pluses before current node
        if self.wrapper.plussed.0.len() != 0 {
            data.push_str("/*COCCIVAR*/");
            for plusbef in &self.wrapper.plussed.0 {
                let dat = plusbef.getunformatted();
                // eprientln!("{:?}", date;
                data.push_str(dat.trim());
                data.push(' '); //THis is imp
            }
            // // eprintln!("{:?}, {:?}", data, self.totoken());
            // data = remexspaces(data);
        }

        // Spaces before curent node
        if !self.wrapper.isremoved {
            //// eprintln!("{:?} \"{}\"", data, self.wrapper.wspaces.0);
            data.push_str(&format!("{}", self.wrapper.wspaces.0));
            // data.push_str(&format!("{}", self.wrapper.wspaces.0));
        }

        // Main node
        if self.children.len() == 0 && !self.wrapper.isremoved {
            data.push_str(&format!("{}", self.totoken()));
        } else {
            for i in &self.children {
                data.push_str(&i.getunformatted());
            }
        }

        // Spaces after node
        if !self.wrapper.isremoved {
            //// eprintln!("{:?} \"{}\"", data, self.wrapper.wspaces.1 );
            data.push_str(&format!("{}", self.wrapper.wspaces.1));
        }

        let mut plussed1 = String::new();
        // Plusses after current node
        if self.wrapper.plussed.1.len() != 0 {
            plussed1.push_str("/*COCCIVAR*/");
            for plusaft in &self.wrapper.plussed.1 {
                //    println!("plusaft - {:?}", self.astnode.to_string());
                let dat = plusaft.getunformatted();
                plussed1.push_str(dat.trim());
            }
            // plussed1 = remexspaces(plussed1);
            data.push_str(&plussed1)
        }

        //println!("returning - {}", data);
        return data;
    }

    pub fn writetotmpnamedfile(&self, randfile: &NamedTempFile) {
        let data = self.getstring();
        randfile
            .as_file()
            .write_all(data.as_bytes())
            .expect("The project directory must be writable by cfr");
        //write!(randfile, "{}", &data).expect("The project directory must be writable by cfr.");
    }

    pub fn writeunformatted(&self, randfile: &NamedTempFile) {
        let data = self.getunformatted();
        randfile
            .as_file()
            .write_all(data.as_bytes())
            .expect("The project directory must be writable by cfr");
        //write!(randfile, "{}", &data).expect("The project directory must be writable by cfr.");
    }

    pub fn into_preorder<'b>(&'b self) -> Vec<&'b Rnode> {
        fn aux<'c>(snode: &'c Rnode) -> Vec<&'c Rnode> {
            if snode.children.is_empty() {
                return vec![snode];
            } else {
                snode.children.iter().flat_map(|x| aux(x)).collect_vec()
            }
        }

        aux(self)
    }

    pub(crate) fn into_preorder_mut<'b>(&'b mut self) -> Vec<&'b mut Rnode> {
        fn aux<'c>(rnode: &'c mut Rnode) -> Vec<&'c mut Rnode> {
            if rnode.children.is_empty() {
                return vec![rnode];
            } else {
                rnode.children.iter_mut().flat_map(|x| aux(x)).collect_vec()
            }
        }

        aux(self)
    }

    pub fn isid(&self) -> bool {
        let c = |c: &SyntaxKind| match c {
            PATH | PATH_SEGMENT | NAME | NAME_REF | PATH_EXPR => return true,
            _ => {
                return self.ispat();
            }
        };

        self.kinds().iter().any(c)
    }

    pub fn islifetime(&self) -> bool {
        let c = |c: &SyntaxKind| match c {
            LIFETIME | LIFETIME_ARG | LIFETIME_PARAM => true,
            _ => false
        };

        self.kinds().iter().any(c)
    }

    pub fn isitem(&self) -> bool {
        use SyntaxKind::*;

        let c = |c: &SyntaxKind| match c {
            CONST | ENUM | EXTERN_BLOCK | EXTERN_CRATE | FN | IMPL | MACRO_CALL | MACRO_RULES | MACRO_DEF
            | MODULE | STATIC | STRUCT | TRAIT | TYPE_ALIAS | UNION | USE => true,
            _ => false,
        };

        self.kinds().iter().any(c)
    }

    pub fn isparam(&self) -> bool {
        let c = |c: &SyntaxKind| match c {
            PARAM | SELF_PARAM => true,
            _ => false,
        };

        self.kinds().iter().any(c)
    }

    pub fn ispat(&self) -> bool {
        let c = |c: &SyntaxKind| match c {
            IDENT_PAT | BOX_PAT | REST_PAT | LITERAL_PAT | MACRO_PAT | OR_PAT | PAREN_PAT | PATH_PAT
            | WILDCARD_PAT | RANGE_PAT | RECORD_PAT | REF_PAT | SLICE_PAT | TUPLE_PAT | TUPLE_STRUCT_PAT
            | CONST_BLOCK_PAT => true,
            _ => false,
        };

        self.kinds().iter().any(c)
    }

    pub fn istype(&self) -> bool {
        use SyntaxKind::*;

        let c = |c: &SyntaxKind| match c {
            ARRAY_TYPE | DYN_TRAIT_TYPE | FN_PTR_TYPE | FOR_TYPE | IMPL_TRAIT_TYPE | INFER_TYPE
            | MACRO_TYPE | NEVER_TYPE | PAREN_TYPE | PATH_TYPE | PTR_TYPE | REF_TYPE | SLICE_TYPE
            | TUPLE_TYPE | TYPE_PARAM => true,
            //NAME is not a type but, since we want to alter struct/enum
            //definitions too we include that
            _ => false,
        };

        self.kinds().iter().any(c)
    }

    pub fn isexprlist(&self) -> bool {
        self.has_kind(&SyntaxKind::ARG_LIST)
    }

    pub fn isexpr(&self) -> bool {
        let c = |c: &SyntaxKind| match c {
            TUPLE_EXPR
            | ARRAY_EXPR
            | PAREN_EXPR
            | PATH_EXPR
            | CLOSURE_EXPR
            | IF_EXPR
            | WHILE_EXPR
            | LOOP_EXPR
            | FOR_EXPR
            | CONTINUE_EXPR
            | BREAK_EXPR
            | RETURN_EXPR
            | YIELD_EXPR
            | LET_EXPR
            | UNDERSCORE_EXPR
            | MACRO_EXPR
            | MATCH_EXPR
            | RECORD_EXPR
            | RECORD_EXPR_FIELD_LIST
            | RECORD_EXPR_FIELD
            | CALL_EXPR
            | INDEX_EXPR
            | METHOD_CALL_EXPR
            | FIELD_EXPR
            | AWAIT_EXPR
            | TRY_EXPR
            | CAST_EXPR
            | REF_EXPR
            | PREFIX_EXPR
            | RANGE_EXPR
            | BIN_EXPR
            | EXPR_STMT
            | LITERAL
            | NAME_REF => true,
            _ => false,
        };

        self.kinds().iter().any(c)
    }

    pub fn equals(&self, node: &Rnode) -> bool {
        if self.children.len() != node.children.len() {
            return false;
        } else if self.children.len() == 0 && node.children.len() == 0 {
            return self.totoken() == node.totoken();
        } else {
            for (a, b) in izip!(&self.children, &node.children) {
                if !a.equals(b) {
                    return false;
                }
            }
            return true;
        }
    }

    pub fn getpos(&self) -> (usize, usize) {
        (self.wrapper.info.charstart, self.wrapper.info.charend)
    }

    pub fn get_spaces_right(&self) -> String {
        let len = self.children.len();
        if len == 0 {
            //// eprintln!("{} RIGHT \"{}\"", node.getunformatted(), estring);
            return self.wrapper.wspaces.1.clone();
        } else {
            //println!("deeper to {:?}", node.children[len - 1].kind());
            return self.children[len - 1].get_spaces_right();
        }
    }
}

impl Debug for Rnode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rnode")
            .field("astnode", &self.getunformatted())
            .field("children", &self.children)
            .finish()
    }
}

pub fn vec_rnode_eq(a: &Vec<Rc<Rnode>>, b: &Vec<Rc<Rnode>>) -> bool {
    if a.len() == 0 && b.len() == 0 {
        return true;
    }
    let mut ai = 0;
    let mut bi = 0;
    while ai < a.len() && bi < b.len() {
        let curra = &a[ai];
        let currb = &b[bi];
        if curra.has_kind(&SyntaxKind::COMMA) {
            ai += 1;
            continue;
        }
        if currb.has_kind(&SyntaxKind::COMMA) {
            bi += 1;
            continue;
        }

        if **curra != **currb {
            return false;
        }

        ai += 1;
        bi += 1;
    }

    match (ai == a.len(), bi == b.len()) {
        (true, true) => {
            return true;
        }
        (true, false) => {
            // bi still has elements left
            if bi == b.len() - 1 && b[bi].has_kind(&SyntaxKind::COMMA) {
                return true;
            } else {
                // more than one argument or that argument not being a comma
                return false;
            }
        }
        (false, true) => {
            // ai still has elements left
            if ai == a.len() - 1 && a[ai].has_kind(&SyntaxKind::COMMA) {
                return true;
            } else {
                // more than one argument or that argument not being a comma
                return false;
            }
        }
        (false, false) => {
            panic!("Not possible. Atleast one must have reached .len() for the loop to exit");
        }
    }
}
