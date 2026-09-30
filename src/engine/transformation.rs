// SPDX-License-Identifier: GPL-2.0

use std::{
    borrow::Borrow,
    cmp::{max, min},
    collections::HashSet,
    ffi::CStr,
};

use itertools::Itertools;
use pyo3::{
    prelude::*,
    types::{PyAnyMethods, PyDict, PyList},
    PyResult, Python,
};

use crate::{
    commons::{
        info::{DebugInfo, ParseError}, ograph_extended::NodeIndex, util::{show_cfg, show_ctl_graph, workrnode},
    }, ctl::ctl_ast::{GenericSubst, GenericWitnessTree}, debugcocci, dprintln, engine::{
        cocci_vs_rs::{BindingValue, MetavarBinding, Modifiers}, ctl_cocci::{BoundValue, processctl},
    }, interface::interface::CoccinelleForRust, parsing_cocci::{
        ast0::{MetaVar, MetavarName, Snode},
        parse_cocci::Rule,
    }, parsing_rs::{
        ast_rs::{Rcode, Rnode, Wrap},
        control_flow::asts_to_flow,
        parse_rs::processrs,
    },
};

use super::{cocci_vs_rs::Environment, ctl_cocci::CWitnessTree};

// Result because sometimes we get environments with incomplete
// bindings, in that case we do not want to panix but throw
// a proper error
fn copytornodewithenv(snode: Snode, env: &Environment) -> Result<Vec<Rnode>, &'static str> {
    if !snode.wrapper.metavar.isnotmeta() {
        if let Some(mvar) = env
            .bindings
            .iter()
            .find(|x| x.metavarinfo.varname == snode.getstring())
        {
            let value = &mvar.value;
            let mut rnodes = match value {
                BindingValue::Rnode(rnode) => vec![(**rnode).clone()],
                BindingValue::VecRnode(rnodes) => rnodes.iter().map(|rnode| (**rnode).clone()).collect_vec(),
                BindingValue::PyString(valstring) => vec![Rnode::make_fake(
                    crate::parsing_rs::ast_rs::RnodeFakeData::PyString(valstring.to_string()),
                )],
            };
            // let mut rnode = (*(mvar.rnode_or_vecrnode_value())).clone();
            let wsf = format!(" {}", rnodes[0].wrapper.wspaces.0);
            rnodes[0].wrapper.wspaces.0 = wsf;
            return Ok(rnodes);
        } else {
            return Err("All metavariables must be present in environment");
        }
    }
    let kind = snode.kinds().clone();

    let wdummy = Wrap::dummy(snode.children.len());
    // if snode.children.len() == 0 {
    // let dat = snode.getstring().chars().into_iter().collect_vec();
    // if dat.len() == 1 && dat[0].is_ascii_punctuation() {
    // wdummy.wspaces.0 = String::new();
    // }
    // }
    let mut rnode = Rnode::new(wdummy, snode.asttoken, kind, vec![]);
    for child in snode.children {
        rnode.children.extend(copytornodewithenv(child, env)?);
    }
    Ok(vec![rnode])
}

fn snodetornode(snodes: Vec<Snode>, env: &Environment) -> Result<Vec<Rnode>, &'static str> {
    let mut rnodevec = vec![];
    for snode in snodes {
        rnodevec.extend(copytornodewithenv(snode, env)?);
    }
    Ok(rnodevec)
}

pub fn transform(node: &mut Rnode, env: &Environment) {
    let transformmods = &mut |x: &mut Rnode| -> bool {
        let mut shouldgodeeper: bool = false;
        let pos = x.getpos();
        //println!("minuses - {:?}", env.modifiers.minuses.clone());
        for minus in env.modifiers.minuses.clone() {
            if pos == minus || pos.0 >= minus.0 && pos.1 <= minus.1 {
                x.wrapper.isremoved = true;
                debugcocci!("Removed : {}", x.getstring());
                shouldgodeeper = true;
            } else if max(pos.0, minus.0) <= min(pos.1, minus.1) {
                //this if checks for an overlap between the rnode and all minuses
                //(and pluses too which will be added)
                shouldgodeeper = true;
                //if there is even one minus which partially
                //overlaps with the node we go deeper
            }
        }
        for (pluspos, isbef, pluses) in env.modifiers.pluses.clone() {
            // // eprintln!("Pluses - {:?} {:?} {:?}", pluspos, isbef, pluses);
            if pos.0 == pluspos && x.children.len() == 0 && isbef {
                let newrnode = snodetornode(pluses, env);
                if newrnode.is_err() {
                    continue;
                }
                x.wrapper.plussed.0 = newrnode.unwrap();
                // // eprintln!("TESTIG bef {}", x.totoken());
                // // eprintln!("======================== {:?}", x);
            } else if pos.1 == pluspos && x.children.len() == 0 && !isbef {
                let newrnode = snodetornode(pluses, env);
                if newrnode.is_err() {
                    continue;
                }
                x.wrapper.plussed.1 = newrnode.unwrap();
                // println!("TESTIG aft {}", x.totoken());
            } else if pluspos >= pos.0 && pluspos <= pos.1 {
                shouldgodeeper = true;
            }
        }
        return shouldgodeeper;
    };
    workrnode(node, transformmods);
}

fn _trimpatchbindings(patchbindings: &mut Vec<Vec<MetavarBinding>>, usedafter: &HashSet<MetavarName>) {
    for bindings in patchbindings.iter_mut() {
        //this only retains elements which are used later, but this may form duplicares
        bindings.retain(|x| usedafter.contains(&x.metavarinfo));
    }

    let mut tmp = HashSet::new();
    patchbindings.retain(|x| tmp.insert(x.clone()));
    //this line removes duplicates ^
}

pub fn getexpandedbindings(mut bindings: Vec<Vec<MetavarBinding>>) -> Vec<Vec<MetavarBinding>> {
    let mut exbindings = vec![vec![]]; //expanded bindings
    if let Some(tmvars) = bindings.pop() {
        let obindings = getexpandedbindings(bindings.clone());
        for binding in tmvars {
            for mut obinding in obindings.clone() {
                obinding.push(binding.clone());
                exbindings.push(obinding);
            }
        }

        exbindings.remove(0); //removes the first vec![]
    }
    return exbindings;
}

pub fn getfiltered<'a>(mvars: Vec<&MetaVar>, environments: &'a Vec<Environment>) -> Vec<&'a Environment> {
    return environments
        .iter()
        .filter(|env| {
            mvars.iter().all(|mvar| {
                env.bindings
                    .iter()
                    .any(|binding| binding.metavarinfo == mvar.getminfo().0)
            })
        })
        .collect_vec();
}

pub fn merge_env(envs: Vec<Environment>) -> Environment {
    envs.into_iter().fold(Environment::new(), |mut acc, env| {
        for binding in env.bindings {
            if !acc.bindings.contains(&binding) {
                acc.bindings.push(binding);
            }
        }
        // acc.modifiers.add_modifs(env.modifiers);
        acc
    })
}

pub fn save_bindings<'a>(
    saved_bindings: &mut Vec<Environment>,
    forests: Vec<Vec<Vec<Vec<Environment>>>>,
    rule: &Rule,
) {
    for forest in forests {
        // bindings at different places at different root nodes bindings
        for tree in forest {
            // bindings at different places in the same root node
            for witness in tree {
                // A witness -> A bunch of environments
                // Bindings from one ctl formulae can generate more than one environments
                // in the same place in the code because of disjunctions
                let mut tmp_envs = vec![];
                for env in witness {
                    // What about duplicates?
                    if env.bindings.iter().any(|binding| {
                        rule.usedafter
                            .iter()
                            .any(|mvar| mvar.getname() == binding.metavarinfo.varname)
                    }) {
                        // Checking if any variable present in `env` that is present in rule.usedafter
                        // if yes, we add that whole env to saved bindings
                        tmp_envs.push(env.clone());
                    }
                }

                saved_bindings.push(merge_env(tmp_envs));
            }
        }
    }
}

fn remove_foreign_bindings(forests: &mut Vec<Vec<Vec<Vec<Environment>>>>, rule: &Rule) {
    for forest in forests {
        for tree in forest {
            for wit in tree {
                for env in wit {
                    env.bindings.retain(|x| x.metavarinfo.rulename == rule.name);
                }
            }
        }
    }
}

pub fn transformrnodes(
    filename: &str,
    rules: &Vec<Rule>,
    rnodes: Rcode,
    debug: &DebugInfo,
    show_graph: bool,
    pydict: &mut Option<Py<PyDict>>,
) -> Result<(Rcode, bool, usize), ParseError> {
    let mut transformed_code = rnodes;

    // This is for optimization purposes
    let mut is_changed = false;
    
    let mut n_mod_sites: usize = 0;
    let mut saved_environments: Vec<Environment> = vec![];
    for rule in rules {
        match rule.ruletype {
            crate::parsing_cocci::ast0::RuleType::Initialize => {
                todo!()
            }
            crate::parsing_cocci::ast0::RuleType::Script => {
                // First import the file passed in the cli
                let dict = pydict.as_mut().unwrap();
                let metavars = &rule.metavars;

                let _: PyResult<()> = Python::attach(|py| {
                    let dict = dict.bind(py);
                    let ic = rule.body.to_python();
                    let ic = ic.trim();

                    let indented = ic
                        .lines()
                        .map(|line| format!("    {}", line))
                        .collect::<Vec<_>>()
                        .join("\n");
                    let mut wrapped = format!(
                        "
try:
{indented}
    res = {{'locals': locals(), 'error': None}}
except Exception as e:
    res = {{'locals': None, 'error': str(e)}}
",
                        indented = indented // your code already indented by 4 spaces
                    );
                    debugcocci!("{} code - \n{}", rule.name, wrapped);
                    wrapped.push('\0');

                    let python_code = CStr::from_bytes_with_nul(wrapped.as_str().as_bytes())
                        .expect("Could not convert to cstr");

                    'outer: for env in &mut saved_environments {
                        let localdict = PyDict::new(py);
                        // 2) Prepare a fresh locals dict
                        if metavars.len() != 0 {
                            for mvar in metavars {
                                // eprintln!("========== {:?}", mvar);
                                if !mvar.isinherited() {
                                    continue;
                                }
                                match mvar {
                                    MetaVar::Exp((mvar, _, _))
                                    | MetaVar::ExpList((mvar, _, _))
                                    | MetaVar::Id((mvar, _, _))
                                    | MetaVar::Type((mvar, _, _)) => {
                                        if let Some(binding) = env.bindings.iter().find(|binding| {
                                            // eprintln!("{:?}", binding.metavarinfo);
                                            mvar.rulename == binding.metavarinfo.rulename
                                                && mvar.varname == binding.metavarinfo.varname
                                        }) {
                                            let alias = &mvar.alias;
                                            match &binding.value {
                                                value @ BindingValue::VecRnode(_) => {
                                                    let value = value.to_string_vec().expect(
                                                        "Could not convert vecrnodes ro string vector.",
                                                    );
                                                    debugcocci!(
                                                        "Set {} to {:?} in locals {}",
                                                        alias,
                                                        value,
                                                        rule.name
                                                    );
                                                    let list =
                                                        PyList::new(py, value).expect("Could not make list");
                                                    localdict
                                                        .set_item(alias, list)
                                                        .expect("Could not set inherited metavar.");
                                                }
                                                node => {
                                                    let value = node.to_string();
                                                    debugcocci!(
                                                        "Set {} to {} in locals {}",
                                                        alias,
                                                        value,
                                                        rule.name
                                                    );
                                                    localdict
                                                        .set_item(alias, &node.to_string())
                                                        .expect("Could not set inherited metavar.");
                                                }
                                            };
                                        } else {
                                            debugcocci!(
                                                "No matching metavariables found for rule {}",
                                                rule.name
                                            );
                                            // continue outer because all metavars must be present for the
                                            // script to run
                                            continue 'outer;
                                        }
                                    }
                                    _ => {
                                        panic!("Only Expression metavariables can be used. Please check definition of rule {}.", rule.name)
                                    }
                                }
                            }
                        }

                        // debugcocci!("Using globals - {dict:?} and locals - {localdict:?}",);
                        // dprintln!("globals - \n{:?}", dict.keys());
                        // gprintln!("locals - {:?}", localdict);
                        let _ = py.run(python_code, Some(&dict), Some(&localdict));
                        let localvars = localdict.get_item("res")?.expect("Could not find localvars.");
                        let localdict = localvars.cast::<PyDict>()?;
                        let errors = localdict.get_item("error")?.expect("Could not get errors.");

                        if !errors.is_none() {
                            dprintln!("Python Error encountered");
                            dprintln!("{:?}", errors);
                            panic!();
                        }

                        let return_vars = localdict
                            .get_item("locals")?
                            .expect("Could not get saved variables");
                        let return_vars = return_vars.cast::<PyDict>()?;

                        for (key, item) in return_vars {
                            if key.to_string() == "include_match" {
                                if item.to_string() == "False" {
                                    env.bindings = vec![];
                                    env.modifiers = Modifiers {
                                        minuses: vec![],
                                        pluses: vec![],
                                    };
                                    continue 'outer;
                                }
                            }

                            if !metavars.iter().any(|x| x.getname() == key.to_string()) {
                                continue;
                            }
                            env.addbinding(MetavarBinding {
                                metavarinfo: MetavarName {
                                    rulename: rule.name.to_string(),
                                    varname: key.to_string(),
                                    alias: key.to_string(),
                                },
                                value: BindingValue::PyString(item.to_string()),
                                neg: false,
                            });
                        }

                        // eprintln!("{:?}", returnvals);
                    }
                    Ok(())
                });
                // eprintln!("saved_e - {:?}", saved_environments);
            }
            crate::parsing_cocci::ast0::RuleType::Finalize => todo!(),
            crate::parsing_cocci::ast0::RuleType::Normal | crate::parsing_cocci::ast0::RuleType::Type => {
                // debugcocci!("Rule: {}, freevars: {:?}", rule.name, rule.freevars);
                debugcocci!(
                    "Applying rule {}. Saved Environments : {:?}",
                    rule.name,
                    &saved_environments
                );
                // debugcocci!("Expanded bindings: {:?}", expandedbindings);
                let mut rnodes = transformed_code.0.into_iter().map(|x| vec![x]).collect_vec();
                let flows = asts_to_flow(&rnodes);
                let mut forests = vec![];

                // One flow -> One function
                flows.iter().for_each(|flow| {
                    // List of triples -> All the bindings for one rule for one function
                    let triples =
                        processctl(&rule.ctl, &flow, &saved_environments.iter().collect_vec(), *debug, true);

                    // The witness tree including mods and mvar bindings for one unique set of bindings and mods
                    let forest = triples.into_iter().map(|tt1| tt1.2.clone()).collect_vec();

                    // FOR THE LAST TIME THIS IS WHAT EACH VEC IN THE FOREST MEANS
                    // 3. For each match site there is a Triple. Each node site which is represented by a triple
                    // may have multiple modifiers and bindings(an Environment)
                    // 2. So for each flow we get LinkedList<Triple> because there may be multiple match sites
                    // which means Vec<Vec<Environment>>
                    // 2. For a whole flow(function) we get LinkedList<Triple>
                    //

                    // Each witness tree is converted into a Vec<Env>
                    // Each environment is a set of transformations and the associated metavar bindings
                    // So each witness tree returns a list of all matched metavar bindings and the associated mods
                    let forest = forest
                        .into_iter()
                        .map(|tree| tree.into_iter().map(|wit| wittoenv(&wit)).collect_vec())
                        .collect_vec();

                    forests.push(forest);
                });
                // eprintln!("forests - {:#?}", forests);

                forests.iter().enumerate().for_each(|(i, forest)| {
                    is_changed = true;
                    n_mod_sites += transformrnode(forest, &mut rnodes[i][0]);
                });

                remove_foreign_bindings(&mut forests, rule);
                // debugcocci!("NNN -> {saved_environments:?}",);
                save_bindings(&mut saved_environments, forests, rule);
                debugcocci!(
                    "Saved Bindings after Rule {} -> {:?}",
                    rule.name,
                    saved_environments
                );

                let transformedstring = rnodes.iter().fold(String::new(), |mut acc, rnode| {
                    acc.push_str(&rnode[0].getunformatted());
                    acc
                });

                //TODO this part can be improved. instead of reparsing the whole string
                //we modify rnode.finalizetransformation() such that in addition to doing
                //transformations it also deals with the character positions properly,
                //updating them in the new code for the minuses to work
                //removes unneeded and duplicate bindings
                if show_graph {
                    show_ctl_graph()
                }
                // dbg!(&transformedstring);
                transformed_code = match processrs(
                    &transformedstring,
                    &format!("{filename}_rule{rulename}", rulename = rule.name),
                ) {
                    Ok(node) => node,
                    Err(errors) => {
                        return Err(ParseError::RULEERROR(
                            rule.name.clone(),
                            errors,
                            transformedstring,
                        ));
                        //this error is thrown if a previous transformation does
                        //some weird syntactically wrong transformation
                    }
                };
            }
        }
    }
    return Ok((transformed_code, is_changed, n_mod_sites));
}

pub fn transformfile(
    filename: &str,
    args: &CoccinelleForRust,
    rules: &Vec<Rule>,
    rustcode: String,
    pydict: &mut Option<Py<PyDict>>,
) -> Result<(Rcode, bool, usize), ParseError> {
    let parsedrnode = processrs(&rustcode, filename);
    debugcocci!(
        "Rnode - {:?}",
        parsedrnode
            .as_ref()
            .unwrap()
            .0
            .iter()
            .for_each(|x| x.print_tree())
    );
    let transformedcode = match parsedrnode {
        Ok(node) => node,
        Err(errors) => {
            return Err(ParseError::TARGETERROR(errors, rustcode));
        }
    };
    //If this passes then The rnode has been parsed successfully

    if let Some(func) = &args.show_cfg {
        let asts = &transformedcode
            .0
            .clone()
            .into_iter()
            .map(|x| vec![x])
            .collect_vec();
        let flows = asts_to_flow(asts);

        if func == "all" {
            flows.into_iter().for_each(|flow| {
                show_cfg(&flow);
            })
        } else {
            flows
                .iter()
                .find(|x| {
                    x.get_node(NodeIndex(3))
                        .data()
                        .rnode()
                        .unwrap()
                        .getstring()
                        .trim()
                        .to_lowercase()
                        .starts_with(func.to_lowercase().as_str())
                })
                .map(|x| show_cfg(x));
        }
    }

    if args.show_ctl {
        rules.iter().for_each(|rule| eprintln!("{}", rule.ctl));
    }

    return transformrnodes(
        filename,
        rules,
        transformedcode,
        &args.verbose_ctl_engine,
        args.show_ctl_graph,
        pydict,
    );
}

pub fn transformfile_with_types(
    filename: &str,
    args: &CoccinelleForRust,
    rules: &Vec<Rule>,
    node: Rcode,
    pymodule: &mut Option<Py<PyDict>>,
) -> Result<(Rcode, bool, usize), ParseError> {
    //If this passes then The rnode has been parsed successfully
    let transformedcode = node;

    if let Some(func) = &args.show_cfg {
        let asts = &transformedcode
            .0
            .clone()
            .into_iter()
            .map(|x| vec![x])
            .collect_vec();
        let flows = asts_to_flow(asts);

        if func == ".all" {
            flows.into_iter().for_each(|flow| {
                show_cfg(&flow);
            })
        } else {
            flows
                .iter()
                .find(|x| {
                    x.get_node(NodeIndex(3))
                        .data()
                        .rnode()
                        .unwrap()
                        .getstring()
                        .trim()
                        == func
                })
                .map(|x| show_cfg(x));
        }
    }

    if args.show_ctl {
        rules.iter().for_each(|rule| eprintln!("{}", rule.ctl));
    }

    return transformrnodes(
        filename,
        rules,
        transformedcode,
        &args.verbose_ctl_engine,
        args.show_ctl_graph,
        pymodule,
    );
}

fn _display(pad: String, wit: CWitnessTree) {
    match wit {
        GenericWitnessTree::Wit(_state, _subs, _, witforest) => {
            // eprintln!("{}{:?}", pad, state);
            // eprintln!("{}{:?}", pad, subs);
            for wit in witforest {
                _display(format!("{}    ", pad), wit);
            }
        }
        GenericWitnessTree::NegWit(_) => todo!(),
    }
}

fn wittoenv(wit: &CWitnessTree) -> Vec<Environment> {
    // // eprintln!("Env - {:?}", envs);
    // let mut genvs = vec![];
    let mut env = Environment::new();
    let mut new_envs = vec![];
    // let mut flag = None;
    match wit {
        GenericWitnessTree::Wit(_state, subs, _, witforest) => {
            for sub in subs {
                match sub.borrow() {
                    GenericSubst::Subst(mvar, value) => match value {
                        BoundValue::Sub(node) => {
                            // flag = Some(true);
                            env.addbinding(MetavarBinding {
                                metavarinfo: mvar.clone(),
                                value: BindingValue::Rnode(node.clone()),
                                neg: false,
                            })
                            // genvs.extend(cv);
                        }
                        BoundValue::Mod(modif) => {
                            // flag = Some(false);
                            // eprintln!("Added mdso - {:?}", modif);
                            env.modifiers.add_modifs(modif.clone());
                        }
                        BoundValue::Label(_label) => {
                            panic!("Should not come here")
                        }
                        BoundValue::Paren(_) => {
                            panic!("Should not come here")
                        }
                        BoundValue::ValString(val) => {
                            env.addbinding(MetavarBinding {
                                metavarinfo: mvar.clone(),
                                value: BindingValue::PyString(val.to_string()),
                                neg: false,
                            });
                        }
                        BoundValue::MultiSub(rnodes) => {
                            env.addbinding(MetavarBinding {
                                metavarinfo: mvar.clone(),
                                value: BindingValue::VecRnode(rnodes.clone()),
                                neg: false,
                            });
                        }
                    },
                    GenericSubst::NegSubst(_, _) => {}
                }
            }

            // if flag.as_ref().unwrap() == &(witforest.len() > 0) {
            //     eprintln!(
            //         "Substitution found but no related modifier. Does your patch have modifiers (-/+) ?"
            //     );
            // }
            // if flag.unwrap() {
            // eprintln!("curr env - {:?}", env);
            for wit in witforest {
                let next_envs = wittoenv(wit);
                for next_env in next_envs {
                    let mut new_env = env.clone();
                    new_env.addbindings(&next_env.bindings.iter().collect_vec());
                    new_env.modifiers.add_modifs(next_env.modifiers);
                    new_envs.push(new_env);
                }
            }
            // eprintln!("new envs = {:?}", new_envs);
            // }
        }
        GenericWitnessTree::NegWit(_) => {}
    }

    // if flag.is_none() {
    //     return envs;
    // }
    if new_envs.len() == 0 {
        return vec![env];
    } else {
        return new_envs;
    }
}

fn transformrnode(trees: &Vec<Vec<Vec<Environment>>>, rnode: &mut Rnode) -> usize {
    // // eprintln!("transforming");
    // eprintln!("trees - {:?}", trees);
    // rnode.print_tree();
    let mut nsites: usize = 0;
    for tree in trees {
        //tree is one of the changes
        // // eprintln!("len -= {}", trees.len());
        for envs in tree {
            envs.into_iter().for_each(|env| {
                if env.modifiers.has_mods() {
                    nsites += 1;
                }
                transform(rnode, &env);
            });
        }
    }

    return nsites;
}
