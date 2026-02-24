// SPDX-License-Identifier: GPL-2.0

use itertools::Itertools;
use ra_ide_db::line_index::LineIndex;
use ra_parser::SyntaxKind;
use ra_syntax::{NodeOrToken, SourceFile, SyntaxElement, SyntaxNode, SyntaxToken};
use std::vec;

use crate::{
    commons::{
        info::{Modkind, EDITION},
        util::worksnode,
    },
    debugcocci,
};

use super::ast0::{fill_wrap, Snode};

type Tag = SyntaxKind;

static DELIMS: &[Tag] = &[Tag::SEMICOLON, Tag::COLON];

fn surrounding_tokens_match(starting_token: &SyntaxToken, ending_token: &SyntaxToken) -> bool {
    match starting_token.kind() {
        Tag::L_PAREN => ending_token.kind() == Tag::R_PAREN,
        Tag::L_ANGLE => ending_token.kind() == Tag::R_ANGLE,
        Tag::L_CURLY => ending_token.kind() == Tag::R_CURLY,
        Tag::L_BRACK => ending_token.kind() == Tag::R_BRACK,
        _ => false,
    }
}

fn ttree_to_expr_list(
    tnode: &SyntaxNode,
    modkind: Modkind,
    whitespace: String,
    gindex: &mut usize,
) -> Result<(Snode, Modkind), String> {
    // This part basically converts any weird looking macro into a function call with commas

    let tt = tnode.to_string();
    let mut ttchildren = tnode.children_with_tokens();

    // Startig and ending parans/bracks etc

    let surrounding_tokens = ttchildren.next().unwrap(); // is not empty tokentree

    assert!(surrounding_tokens_match(
        &surrounding_tokens.as_token().unwrap(),
        &ttchildren.last().unwrap().as_token().unwrap(),
    ));

    let tt = &tt[1..tt.len() - 1];

    // debugcocci!("{:?}", tt);
    let wrapped = format!(
        // Wrap macro token tree inside a dummy fn + call so it can be parsed as regular Rust.
        "fn func() {{
            fcall({})
        }}",
        tt
    );

    debugcocci!("{}", wrapped);
    let mut lindex = LineIndex::new(&wrapped);

    let mut parse = SourceFile::parse(&wrapped, EDITION);
    let errors = parse.errors();
    let mut err_str = String::new();

    let mut new_node = String::new();
    let mut curr_delim_token = None;
    if !errors.is_empty() {
        //Try to parse with different delims

        for delim in DELIMS {
            for child in tnode.children_with_tokens() {
                // eprintln!("=== {:?}", child);
                match child.as_token() {
                    Some(token) if token.kind() == *delim => {
                        new_node.push_str(", ");
                        // eprintln!("====================");
                        curr_delim_token = Some(token.clone());
                    }
                    Some(token) => {
                        new_node.push_str(&token.to_string());
                    }
                    None => {
                        new_node.push_str(&child.as_node().unwrap().to_string());
                    }
                }
                // new_node.push_str(&child.to_string());
            }

            if curr_delim_token.is_some() {
                let tt = new_node;
                let tt = &tt[1..tt.len() - 1];
                // debugcocci!("{:?}", tt);
                let wrapped = format!(
                    // Wrap macro token tree inside a dummy fn + call so it can be parsed as regular Rust.
                    "fn func() {{
                    fcall({})
                    }}",
                    tt
                );

                debugcocci!("{}", wrapped);
                lindex = LineIndex::new(&wrapped);

                parse = SourceFile::parse(&wrapped, EDITION);
                let errors = parse.errors();

                if errors.is_empty() {
                    break;
                }

                // If here then theres an error
                new_node = String::new();
                curr_delim_token = None;
            }
        }

        if curr_delim_token.is_none() {
            // Convert parser diagnostics to human-readable positions for error reporting.
            for error in errors {
                let lindex = lindex.line_col(error.range().start());
                err_str.push_str(&format!(
                    "Error : {} at line: {}, col {}\n",
                    error.to_string(),
                    lindex.line,
                    lindex.col
                ));
                err_str.push_str(&format!("{}\n", parse.syntax_node().to_string()));
            }
            return Err(err_str);
        }
    }

    let root = parse.syntax_node();

    let (mut snode, modkind) = work_node(
        &lindex,
        SyntaxElement::Node(root),
        modkind,
        whitespace,
        gindex,
        false,
    );

    // snode.print_tree_kinds();

    // Extract the argument list subtree from the synthesized call expression.
    let mut args = snode //souuce, fn
        .children[3] //blockexpr, stmtlist
        .children[1] //callexpr
        .children
        .remove(1); //arglist

    //removing sorrounding brackets of fcall
    // args.children.remove(0);
    // args.children.remove(args.children.len() - 1);

    let info = args.children[0].wrapper.info.clone();

    //This makes it as if the expression starts at the start
    //of the file. Later an offset will be added in the calling
    //function
    args.children.iter_mut().for_each(|x| {
        worksnode(x, (), &mut |node, _| {
            node.wrapper.info.pos_info.subtract(info.pos_info.clone());
        })
    });
    args.wrapper.set_pos_to_children(&args.children);

    // Fix the changed delims
    if let Some(delim) = curr_delim_token {
        for child in args.children.iter_mut() {
            if child.has_kind(&Tag::COMMA) {
                child.change_kinds(&[delim.kind()]);
                child.asttoken = Some(NodeOrToken::Token(delim.clone()));
            }
        }
    }

    ttchildren = tnode.children_with_tokens();
    // Change the sorrounding tokens if they are diff, for example [] which
    // has been changed when wrapping in a function
    args.children[0].change_kinds(&[surrounding_tokens.kind()]);
    args.children[0].asttoken = Some(surrounding_tokens.clone());
    let lastchild = args.children.last_mut().unwrap();
    let lasttoken = ttchildren.last().unwrap();
    lastchild.change_kinds(&[lasttoken.kind()]);
    lastchild.asttoken = Some(lasttoken.clone());

    return Ok((args, modkind));

    //let exprlist = node.chil;
}

// fn is_dots(node: &Syntaxnode) -> bool {
//     let child = node.first_child().unwrap();
//     if child.kind() == syntaxkind::macro_expr {
//         return node.to_string() == wildcard;
//     }
//     false
// }

pub fn copy_offsets_to_tokens(a: &mut Snode, b: &mut Snode) -> Result<(), ()> {
    // debugcocci!(
    //     "Before copying offsets: ({}, {})",
    //     a.wrapper.info.pos_info.offset,
    //     a.wrapper.info.pos_info.cend
    // );
    let tmp = a.getstring();
    let tmpb = b.getstring();
    let atokens = a
        .into_preorder_mut()
        .into_iter()
        .map(|x| {
            x.get_snode()
                .expect("Disjunctions inside macros are not supported yet.")
        })
        .collect_vec();
    let mut btokens = b
        .into_preorder_mut()
        .into_iter()
        .map(|x| {
            x.get_snode()
                .expect("Disjunctions inside macros are not supported yet")
        })
        .collect_vec();
    pre_process_old_node(&mut btokens);

    if !(atokens.len() == btokens.len()) {
        // Token count mismatch after conversion; bail with debug info.
        debugcocci!("[INTERNAL ERROR] After conversion of macro token tree to exprlist, the number of tokens differ.\n{:?}-{}\n{:?}-{}",
        atokens, tmp,
        btokens, tmpb);
        return Err(());
    }

    // Copy positional info from original tokens into freshly parsed tokens.
    for (a, b) in std::iter::zip(atokens.into_iter(), btokens.iter()) {
        a.wrapper.info.pos_info.set(b.wrapper.info.pos_info.clone());
        // eprintln!("{:?} {:?}", a.wrapper.info.pos_info.offset, a.wrapper.info.pos_info.cend);
    }
    // Also copying for the parent
    a.wrapper.info.pos_info.set(b.wrapper.info.pos_info.clone());

    // debugcocci!(
    //     "After copying offsets: ({}, {})",
    //     a.wrapper.info.pos_info.offset,
    //     a.wrapper.info.pos_info.cend
    // );

    return Ok(());
}

pub fn pre_process_old_node(rnodes: &mut Vec<&mut Snode>) {
    // Merge consecutive ':' tokens into a single '::' token to match parser output.
    let mut to_rem = vec![];
    for (i, child) in rnodes.iter().enumerate() {
        if child.has_kind(&SyntaxKind::COLON) && rnodes[i + 1].has_kind(&SyntaxKind::COLON) {
            to_rem.push(i);
        }
    }

    for i in to_rem.iter().rev() {
        let tmp = rnodes.remove(i + 1);
        rnodes.get_mut(*i).unwrap().wrapper.info.pos_info.cend = tmp.wrapper.info.pos_info.cend;
        rnodes.get_mut(*i).unwrap().change_kinds(&[SyntaxKind::COLON2]);
    }
}

// pub fn try_parse_macro(
//     node: &SyntaxElement,
//     modkind: Modkind,
//     whitespace: String,
//     gindex: &mut usize,
// ) -> Option<(Snode, Modkind)> {
//     None
// }

pub fn work_node<'a>(
    lindex: &LineIndex,
    node: SyntaxElement,
    gmodkind: Modkind,
    whitespace: String,
    gindex: &mut usize,
    force_ignore_token_tree: bool, //default false
) -> (Snode, Modkind) {
    let wrap_node = &|lindex: &LineIndex,
                      node: SyntaxElement,
                      modkind: Modkind,
                      df: &mut dyn FnMut(&SyntaxElement, Modkind, &mut usize) -> (Vec<Snode>, Modkind),
                      whitespace: String,
                      s_index: &mut usize|
     -> (Snode, Modkind) {
        *s_index = *s_index + 1;
        let mut wrapped = fill_wrap(&lindex, &node, *s_index);
        let mut kinds = vec![node.kind()];
        let (mut children, modkind) = df(&node, modkind, s_index);
        // If no children, keep current node; if one child, collapse wrapper onto child.
        let node = if children.len() == 0 {
            if !modkind.is_context() {
                wrapped.is_modded = true;
                debugcocci!("{}:{:?} set to {:?}", node.to_string(), node.kind(), modkind)
            }
            wrapped.setmodkind(modkind);
            Some(node)
        } else if children.len() == 1 {
            let child = children.remove(0);
            kinds.extend(child.kinds());

            // node = child.asttoken;
            children = child.children;
            wrapped.setmodkind(child.wrapper.mcodekind.to_modkind());

            child.asttoken
        } else {
            None
        };
        // let mut node = if children.len() == 0 { Some(node) } else { None };

        let mut snode = Snode {
            wrapper: wrapped,
            dot_data: crate::parsing_cocci::ast0::Dots::NoDots,
            fake_data: crate::parsing_cocci::ast0::FakeData::VeryReal,
            is_disj: false,
            asttoken: node, //Change this to SyntaxElement
            kind: kinds,
            children,
        };
        snode.attach_wspaces_back(whitespace);

        // DEPRECATED
        // if snode.kind() == SyntaxKind::EXPR_STMT && snode.children.len() == 1 {
        //     // this means there is an expression statement without a ; at the ens
        //     //the reason these are removed because rust-analyzer seems to alter between
        //     //assigning ExprStmt and IfExprs(maybe others too)
        //     return snode.children.into_iter().next().unwrap();
        // }
        // // eprintln!("return {:?}", modkind);
        (snode, modkind)
    };

    let df = &mut |node: &NodeOrToken<SyntaxNode, SyntaxToken>,
                   mut modkind: Modkind,
                   s_index: &mut usize|
     -> (Vec<Snode>, Modkind) {
        // // eprintln!("got {:?}", modkind);
        let mut children: Vec<Snode> = vec![];
        let mut whitespace = String::new();
        //let mut children = vec![];

        match node {
            SyntaxElement::Node(node) => {
                for child in node.children_with_tokens() {
                    // // eprintln!("next {:?}", child.kind());
                    match child.kind() {
                        Tag::TOKEN_TREE if !force_ignore_token_tree =>
                        //checks if the currently processed macro is a disj
                        {
                            let (mut exprlist, tmpm) = match ttree_to_expr_list(
                                child.as_node().unwrap(),
                                modkind,
                                whitespace.clone(),
                                s_index,
                            ) {
                                Ok(exprlist) => exprlist,
                                Err(_) => {
                                    // if let Some(exprlist) = try_parse_macro(child, modkind, whitespace.clone(), s_index) {
                                    // return exprlist;
                                    // }
                                    // If parsing fails, fall back to raw traversal without token-tree expansion.
                                    let ret = work_node(lindex, child, modkind, whitespace, s_index, true);
                                    whitespace = String::new();
                                    modkind = ret.1;
                                    children.push(ret.0);
                                    continue;
                                }
                            };
                            whitespace = String::new();

                            modkind = tmpm;
                            let mut oldnode = work_node(lindex, child, modkind, String::new(), s_index, true);

                            // Sync positional info between parsed exprlist and original token tree leaves.
                            if let Ok(_) = copy_offsets_to_tokens(&mut exprlist, &mut oldnode.0) {
                                exprlist.wrapper.set_pos_to_children(&exprlist.children);
                                //position is fixed only for errors
                                children.push(exprlist);
                            } else {
                                // On mismatch, revert to original node to preserve correctness.
                                whitespace = String::new();
                                modkind = oldnode.1;
                                children.push(oldnode.0);
                                continue;
                            }
                        }
                        Tag::WHITESPACE => {
                            // Accumulate whitespace; attach later to next non-whitespace node.
                            whitespace.push_str(&child.to_string());
                        }
                        _ => {
                            // Regular child traversal.
                            let (child, md) = work_node(lindex, child, modkind, whitespace, s_index, false);
                            whitespace = String::new();
                            children.push(child);
                            modkind = md;
                            // modkind = None;
                        }
                    }
                }
            }
            SyntaxElement::Token(_token) => {
                // Leaf tokens are skipped here; wrapper layer already handles them.
            }
        }
        // // eprintln!("Leaving {:?}", modkind);
        (children, modkind)
    };

    wrap_node(lindex, node, gmodkind, df, whitespace, gindex)
}
