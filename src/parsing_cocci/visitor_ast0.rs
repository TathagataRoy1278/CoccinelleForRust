// SPDX-License-Identifier: GPL-2.0

use ra_ide_db::line_index::LineIndex;
use ra_parser::SyntaxKind;
use ra_syntax::SyntaxElement;
use std::vec;

use crate::commons::{
    info::{Modkind, COCCI_DISJ_ID, MINUS_MOD_END, MINUS_MOD_START, PLUS_MOD_END, PLUS_MOD_START, WILDCARD},
    util::worksnode,
};

use super::ast0::{wrap_root, Snode};

type Tag = SyntaxKind;

fn ttree_to_expr_list(tt: String) -> Result<Vec<Snode>, &'static str> {
    let wrapped = format!(
        "fn func() {{
            fcall({})
        }}",
        tt
    );

    let mut rnode = wrap_root(&wrapped)?;

    let mut args = rnode //souuce, fn
        .children[3] //blockexpr, stmtlist
        .children[1] //callexpr
        .children
        .remove(1); //arglist

    //removing sorrounding brackets of fcall
    args.children.remove(0);
    args.children.remove(args.children.len() - 1);

    let info = args.children[0].wrapper.info.clone();

    //This makes it as if the expression starts at the start
    //of the file. Later an offset will be added in the calling
    //function
    args.children.iter_mut().for_each(|x| {
        worksnode(x, (), &mut |node, _| {
            node.wrapper.info.pos_info.subtract(info.pos_info.clone());
        })
    });

    return Ok(args.children);

    //let exprlist = node.chil;
}

// fn is_dots(node: &Syntaxnode) -> bool {
//     let child = node.first_child().unwrap();
//     if child.kind() == syntaxkind::macro_expr {
//         return node.to_string() == wildcard;
//     }
//     false
// }

fn get_modkind(st: &str) -> Modkind {
    match st {
        MINUS_MOD_START => Modkind::Minus,
        PLUS_MOD_START => Modkind::Plus,
        MINUS_MOD_END | PLUS_MOD_END => Modkind::Context,
        _ => {
            panic!("Unknown modifier.")
        }
    }
}

pub fn work_node<'a>(
    lindex: &LineIndex,
    wrap_node: &dyn Fn(
        &LineIndex,
        SyntaxElement,
        Modkind,
        &mut dyn FnMut(&SyntaxElement) -> (Vec<Snode>, Modkind),
    ) -> Snode,
    node: SyntaxElement,
    gmodkind: Modkind,
) -> (Snode, Modkind) {
    let mut modkind: Modkind = gmodkind;
    let node = wrap_node(lindex, node, gmodkind, &mut |node| -> (Vec<Snode>, Modkind) {
        let mut children = vec![];
        //let mut children = vec![];

        match node {
            SyntaxElement::Node(node) => {
                for child in node.children_with_tokens() {
                    match child.kind() {
                        // Tag::WHITESPACE => {}
                        Tag::COMMENT => {
                            // let commlen: usize = child.text_range().len().into();
                            let commstr = child.to_string();
                            if (commstr == MINUS_MOD_START
                                || commstr == MINUS_MOD_END
                                || commstr == PLUS_MOD_START
                                || commstr == PLUS_MOD_END)
                                && lindex.line_col(child.text_range().start()).col == 0
                            {
                                //checks for /*??*/ modifiers
                                modkind = get_modkind(&commstr);
                                //in the next iteration the node gets the modkind
                            } else if child.to_string().eq(WILDCARD) {
                                let mut wc =
                                    Snode::make_wildcard(super::ast0::Mcodekind::Context(vec![], vec![])); //the mcode here is just a dummy

                                if !modkind.is_context() {
                                    wc.wrapper.is_modded = true;
                                }
                                wc.wrapper.setmodkind(modkind);
                                children.push(wc);
                                modkind = Modkind::Context;
                            }
                        }
                        Tag::TOKEN_TREE
                            if children.len() >= 2
                                && children[children.len() - 2].getstring() != COCCI_DISJ_ID =>
                        //checks if the currently processed macro is a disj
                        {
                            let mut exprlist = match ttree_to_expr_list(child.as_node().unwrap().to_string())
                            {
                                Ok(exprlist) => exprlist,
                                Err(_) => {
                                    let snode = work_node(lindex, wrap_node, child, modkind);
                                    children.push(snode.0);
                                    continue;
                                }
                            };

                            let info = work_node(lindex, wrap_node, child, modkind).0.wrapper.info;

                            //position is fixed only for errors
                            exprlist.iter_mut().for_each(|x| {
                                worksnode(x, (), &mut |node, _| {
                                    node.wrapper.info.pos_info.add(info.pos_info.clone());
                                })
                            });
                            children.extend(exprlist);
                        }
                        _ => {
                            let (child, md) = work_node(lindex, wrap_node, child, modkind);
                            children.push(child);
                            modkind = md;
                            // modkind = None;
                        }
                    }
                }
            }
            SyntaxElement::Token(_token) => {
                // To note
                // Tokens dont have children
                // A token is repeated after every leaf node
                // So the redundancy is removed here
            }
        }
        (children, modkind)
    });

    (node, modkind)
}
