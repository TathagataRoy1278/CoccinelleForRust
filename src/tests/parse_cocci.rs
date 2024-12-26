#[allow(unused_macros)]
macro_rules! parse {
    ($patch: expr) => {{
        let lexer = crate::parsing_cocci::lexer::CocciLexer::new(&$patch);
        smpl_grammar::SPatchParser::new()
            .parse(&$patch, lexer)
            .expect("Not parsed")
    }};
}

#[test]
fn parse_test1() {
    use crate::{parsing_cocci::smpl_grammar::DisjElems, smpl_grammar};

    let patch = "@ rule1 @
    expression x1;
    @@
    ";

    let parsed = parse!(patch);

    println!("{:?}", parsed);
    assert_eq!(
        parsed,
        &[(
            "rule1",
            vec![("expression", vec!["x1"])],
            vec![DisjElems::Mod(("".to_string(), vec![]))],
            false,
            3
        )]
    );
}

#[test]
fn parse_test2() {
    use crate::{parsing_cocci::smpl_grammar::DisjElems, smpl_grammar};

    let patch = "@@
    @@
    e();";

    let parsed = parse!(patch);

    println!("{:?}", parsed);
    assert_eq!(
        parsed,
        &[(
            "",
            vec![],
            vec![DisjElems::Mod(("e();".to_string(), vec![]))],
            false,
            3
        )]
    );
}

#[test]
fn parse_test3() {
    use crate::{parsing_cocci::smpl_grammar::DisjElems, smpl_grammar};

    let patch = "
    @@
    @@
    e();
    ";


    let parsed = parse!(patch);

    println!("{:?}", parsed);
    assert_eq!(
        parsed,
        &[("", vec![], vec![DisjElems::Mod(("e();".to_string(), vec![]))], false, 3)]
    );
}

#[test]
fn parse_test4() {
    use crate::{parsing_cocci::smpl_grammar::DisjElems, smpl_grammar};

    let patch = "
    @@
    @@
    -e();
    +f;
    ";

    let parsed = parse!(patch);

    println!("{:?}", parsed);
    assert_eq!(
        parsed,
        &[("", vec![], vec![DisjElems::Mod(("-e();\n+f;".to_string(), vec![]))], false, 3)]
    );
}
