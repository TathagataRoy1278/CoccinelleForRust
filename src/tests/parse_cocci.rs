use crate::{parsing_cocci::smpl_grammar::DisjElems, smpl_grammar};

#[test]
fn parse_test1() {
    let patch = "@rule1@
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
            vec![DisjElems::Mod(("e;".to_string(), vec![]))]
        )]
    );
}
