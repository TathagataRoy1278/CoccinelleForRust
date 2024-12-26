use crate::parsing_cocci::smpl_grammar::{DisjElems, Metavar};

macro_rules! parse {
    ($patch: expr) => {{
        let lexer = crate::parsing_cocci::lexer::CocciLexer::new(&$patch);
        smpl_grammar::SPatchParser::new()
            .parse(&$patch, lexer)
            .expect("Not parsed")
    }};
}

fn assert_disj(disj1: &Vec<DisjElems>, disj2: &Vec<DisjElems>) {
    let l = disj1.len();
    assert_eq!(disj1.len(), disj2.len());
    for i in 0..l {
        match (&disj1[i], &disj2[i]) {
            (DisjElems::Mod(m1), DisjElems::Mod(m2)) => assert_eq!(m1.0.trim(), m2.0.trim()),
            (DisjElems::Mod(_), DisjElems::DisjBranches(_vec)) => panic!("Cannot match DisjBranch with Mod"),
            (DisjElems::DisjBranches(_vec), DisjElems::Mod(_)) => panic!("Cannot match DisjBranch with Mod"),
            (DisjElems::DisjBranches(vec1), DisjElems::DisjBranches(vec2)) => {
                assert_disj(vec1, vec2);
            }
        }
    }
}

macro_rules! check_parsed {
    ($parsed1: expr, $parsed2: expr) => {
        assert_eq!($parsed1.0, $parsed2.0);
        assert_eq!($parsed1.1, $parsed2.1);

        for _ in 0..3 {
            assert_disj(&$parsed1.2, &$parsed2.2)
        }
    };
}

#[test]
fn parse_test5() {
    use crate::{parsing_cocci::smpl_grammar::DisjElems, smpl_grammar};

    let patch = "
    @@
    @@
    -e(); ... +f;
    ";

    let parsed = parse!(patch);

    println!("{:?}", parsed);
    check_parsed!(
        parsed[0],
        (
            "",
            Vec::<Metavar>::new(),
            vec![DisjElems::Mod(("-e();   +f;".to_string(), vec![6]))]
        )
    );
}
