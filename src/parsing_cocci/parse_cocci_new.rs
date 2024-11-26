use crate::smpl_grammar;

fn process_cocci(contents: &str) -> Vec<usize> {
    let parsed = smpl_grammar::SPatchParser::new()
        .parse(contents)
        .expect("ERROR HANDLING NOT IMPLEMENTED");
    
    todo!()
}
