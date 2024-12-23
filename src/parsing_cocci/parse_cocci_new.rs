use crate::{parsing_cocci::lexer::CocciLexer, smpl_grammar};

fn process_cocci(contents: &str) -> Vec<usize> {
    let lexer = CocciLexer::new(contents);
    let _ = smpl_grammar::SPatchParser::new()
        .parse(contents, lexer)
        .expect("ERROR HANDLING NOT IMPLEMENTED");
    
    todo!()
}
