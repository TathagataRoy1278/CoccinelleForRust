#[test]
fn parse_test1() {

    use crate::{parsing_cocci::smpl_grammar::DisjElems, smpl_grammar};

    let patch = "@ rule1 @
    expression x1;
    @@
    e();";

    let parsed = smpl_grammar::SPatchParser::new()
        .parse(&patch)
        .expect("Not parsed");

    println!("{:?}", parsed);
    assert_eq!(
        parsed,
        &[(
            "rule1",
            vec![("expression", vec!["x1"])],
            vec![DisjElems::Mod(("e();".to_string(), vec![]))]
        )]
    );
}

#[test]
fn parse_test2() {

    use crate::{parsing_cocci::smpl_grammar::DisjElems, smpl_grammar};

    let patch = "@@
    expression x1;
    @@
    e();";

    let parsed = smpl_grammar::SPatchParser::new()
        .parse(&patch)
        .expect("Not parsed");

    println!("{:?}", parsed);
    assert_eq!(
        parsed,
        &[(
            "",
            vec![("expression", vec!["x1"])],
            vec![DisjElems::Mod(("e();".to_string(), vec![]))]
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

    let parsed = smpl_grammar::SPatchParser::new()
        .parse(&patch)
        .expect("Not parsed");

    println!("{:?}", parsed);
    assert_eq!(
        parsed,
        &[(
            "",
            vec![],
            vec![DisjElems::Mod(("e();".to_string(), vec![]))]
        )]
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

    let parsed = smpl_grammar::SPatchParser::new()
        .parse(&patch)
        .expect("Not parsed");

    println!("{:?}", parsed);
    assert_eq!(
        parsed,
        &[(
            "",
            vec![],
            vec![DisjElems::Mod(("e();".to_string(), vec![]))]
        )]
    );
}