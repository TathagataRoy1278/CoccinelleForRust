use itertools::Itertools;

use crate::{
    debugcocci, parsing_cocci::{lexer::CocciLexer, parse_cocci::Rule}, smpl_grammar
};

use super::{
    ast0::{KeepBinding, MetaVar, MetavarType, Snode},
    smpl_grammar::{DisjElems, Metavar},
};

fn process_cocci(contents: &str) -> Vec<usize> {
    let lexer = CocciLexer::new(contents);
    let mut parsed = smpl_grammar::SPatchParser::new()
        .parse(contents, lexer)
        .expect("ERROR HANDLING NOT IMPLEMENTED");

    let (rulename, metavars, patch) = parsed.pop().unwrap();
    todo!()
}

fn parse_cocci(rulename: &str, metavars: &Vec<(&str, Vec<&str>)>, patch: Vec<DisjElems>) {
    let metevars = parse_metavars(&vec![], rulename, metavars);
}

fn parse_metavars(
    rules: &Vec<Rule>,
    rulename: &str,
    metavars: &Vec<(&str, Vec<&str>)>,
) -> (Vec<MetaVar>, bool) {
    fn makemetavar(rules: &Vec<Rule>, rulename: &str, mvar: &str, mtype: &MetavarType) -> MetaVar {
        if !mvar.contains(".") {
            return MetaVar::new(rulename, mvar, mtype, false);
        } else {
            let split = mvar.split(".").collect_vec();
            if split.len() > 2 {
                panic!("Invalid Metavariable: {}", mvar);
            }
            let rule = rules
                .iter()
                .find(|x| x.name == split[0].trim())
                .expect("Invalid inherited Metavar rule");
            let varname = split[1].trim();
            if let Some(mvar) = rule.metavars.iter().find(|x| x.getname() == varname) {
                if let Some(minfo) = rule.unusedmetavars.iter().find(|x| x.getname() == varname) {
                    panic!("Cannot inherit unused metavars")
                }
                debugcocci!("Added Metavar {}.{}", mvar.getrulename(), mvar.getname());
                let inhertedvar = mvar.makeinherited();
                return inhertedvar;
            } else {
                panic!("No metavariable in {} rule {}", varname, split[0]);
            }
        }
    }

    let mut all_mvars: Vec<MetaVar> = vec![];
    let mut has_types = false;

    for (mtype, mvars) in metavars {
        let ty = MetavarType::build(mtype);
        if ty.is_adt() {
            has_types = true;
        }

        for mvar in mvars {
            let mvar = mvar.trim().to_string();
            if !all_mvars.iter().any(|x| x.getname() == mvar) {
                all_mvars.push(makemetavar(rules, rulename, &mvar, &ty));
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

    (all_mvars, has_types)
}

// fn parse_simple(contents: &str) -> Result<Snode, String> {}
