// SPDX-License-Identifier: GPL-2.0

use itertools::Itertools;
use ra_ide::LineIndex;
use ra_parser::SyntaxKind;
use ra_syntax::SyntaxElement;
use std::vec;

use crate::commons::util::{attach_spaces_left, attach_spaces_right, workrnode};

use super::{ast_rs::Rnode, parse_rs::processrs};
type Tag = SyntaxKind;

fn ttree_to_expr_list(tt: String) -> Option<Rnode> {
    let tt = tt.trim();
    let tt = &tt[1..tt.len() - 1];
    let wrapped = format!(
        "fn func() {{
            fcall({})
        }}",
        tt
    );

    let mut rnode = match processrs(&wrapped) {
        Ok(node) => node,
        Err(_) => {
            //In this case the macro is not function like
            //and the tokentree cannot be parsed like function
            //arguments

            return None;
        }
    };

    // rnode.0[0].print_tree();
    // // eprintln!("{:?}", rnode.0[0].children);
    let mut args = rnode.0[0] //fn
        .children[3] //blockexpr stmslist
        .children
        .remove(1) //callexpr
        .children
        .remove(1); //arglist

    // //removing sorrounding brackets of fcall
    // args.children.remove(0);
    // args.children.remove(args.children.len() - 1);

    let info = args.children[0].wrapper.info.clone();

    //This makes it as if the expression starts at the start
    //of the file. Later an offset will be added in the calling
    //function
    args.children.iter_mut().for_each(|x| {
        workrnode(x, &mut |node| {
            node.wrapper.info.subtract(&info);
            true
        });
    });

    return Some(args);

    //let exprlist = node.chil;
}

pub fn copy_offsets_to_tokens(a: &mut Rnode, b: &Rnode) {
    let atokens = a.into_preorder_mut();
    let btokens = b.into_preorder();

    assert_eq!(
        atokens.len(),
        btokens.len(),
        "[INTERNAL ERROR] After conversion of macro token tree to exprlist, the number of tokens differ."
    );

    for (a, b) in std::iter::zip(atokens.into_iter(), btokens.iter()) {
        // eprintln!("Copying {:?} to {:?}", b.wrapper.info, a.wrapper.info);
        a.wrapper.info.set(&b.wrapper.info);
    }
}

pub fn work_node<'a>(
    glindex: &LineIndex,
    wrap_node: &dyn Fn(&LineIndex, SyntaxElement, &dyn Fn(&SyntaxElement) -> Vec<Rnode>) -> Rnode,
    node: SyntaxElement,
    force_no_token_tree: bool,
) -> Rnode {
    wrap_node(glindex, node, &|node| -> Vec<Rnode> {
        let mut children: Vec<Rnode> = vec![];
        let mut estrings: String = String::new();

        match node {
            SyntaxElement::Node(node) => {
                for child in node.children_with_tokens() {
                    match child.kind() {
                        Tag::WHITESPACE | Tag::COMMENT => {
                            estrings.push_str(child.to_string().as_str());
                        }
                        Tag::TOKEN_TREE if !force_no_token_tree => {
                            //Macros being artificially stitched in
                            let mut exprlist = match ttree_to_expr_list(child.as_node().unwrap().to_string())
                            {
                                Some(exprlist) => exprlist,
                                None => {
                                    //Macros could not be parsed
                                    let mut rnode = work_node(glindex, wrap_node, child, true);
                                    attach_spaces_left(&mut rnode, estrings);
                                    estrings = String::new();

                                    children.push(rnode);
                                    continue;
                                }
                            };

                            let oldnode = work_node(glindex, wrap_node, child, true); //Currently clones for macros
                            // oldnode.print_tree();
                            copy_offsets_to_tokens(&mut exprlist, &oldnode);

                            exprlist.set_pos_from_children();
                            // exprlist.print_tree();
                            // panic!();
                            //Adding the offset to the expressions
                            // exprlist.children.iter_mut().for_each(|x| {
                            //     workrnode(x, &mut |node| {
                            //         node.wrapper.info.add(&oldnode.wrapper.info);
                            //         true
                            //     })
                            // });

                            attach_spaces_left(&mut exprlist.children[0], estrings);
                            estrings = String::new();

                            children.push(exprlist);
                        }
                        _ => {
                            let mut newnode = work_node(glindex, wrap_node, child, false);
                            if children.len() != 0 {
                                if estrings.contains("/*COCCIVAR*/") {
                                    //Only in case of this special variable which has been
                                    //injected at rnode.getunformatted() should the whitespaces
                                    // be attached to nodes that come after it

                                    attach_spaces_left(&mut newnode, String::from("/*COCCIVAR*/"));

                                    //Takes only spaces coming before COCCIVAR
                                    //Anything after COCCIVAR in that line is unformatted
                                    estrings = estrings.split("/*COCCIVAR*/").collect_vec()[0].to_string();
                                }
                                //// eprintln!("{} RIGHT \"{}\"", children.last_mut().unwrap().getunformatted(), estrings);
                                attach_spaces_right(children.last_mut().unwrap(), estrings);
                            } else {
                                attach_spaces_left(&mut newnode, estrings);
                            }
                            children.push(newnode);
                            estrings = String::new();
                        }
                    }
                }
                if !estrings.is_empty() {
                    //// eprintln!("{} thisRIGHT \"{}\"", children.last_mut().unwrap().getunformatted(), estrings);
                    attach_spaces_right(children.last_mut().unwrap(), estrings);
                }
            }
            SyntaxElement::Token(_token) => {}
        }
        children
    })
}
