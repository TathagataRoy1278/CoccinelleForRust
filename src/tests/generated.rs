use crate::commons::transformationtest::TransformTest;

static COMMA: TransformTest = TransformTest {
    prefix: "./src/tests/generated/commadots/",
};

static BINDINGS: TransformTest = TransformTest {
    prefix: "./src/tests/generated/bindings/",
};

static RULE: TransformTest = TransformTest {
    prefix: "./src/tests/generated/ruledependance/",
};

static PLUSES: TransformTest = TransformTest {
    prefix: "./src/tests/generated/pluses/",
};

static MINUSES: TransformTest = TransformTest {
    prefix: "./src/tests/generated/minuses/",
};

static EXPR_LISTS: TransformTest = TransformTest {
    prefix: "./src/tests/generated/expr_lists/",
};

static DISJUNCTIONS: TransformTest = TransformTest {
    prefix: "./src/tests/generated/disjunctions/",
};

macro_rules! generate_tests {
    ($r:expr, $($i:expr),*) => {
        paste::paste! {
        $(
            #[test]
            pub fn [<$r:lower _test_ $i>]()

         {
                assert!($r.testtransformation(
                    concat!("test", $i, ".cocci"),
                    concat!("test", $i, ".rs"),
                    concat!("expected", $i, ".rs")
                ));
            }
        )*
        }
    };
}

generate_tests!(COMMA, 1, 2, 3, 4, 5, 6, 7);
generate_tests!(BINDINGS, 1);
generate_tests!(DISJUNCTIONS, 1, 2);
generate_tests!(EXPR_LISTS, 1, 2);
generate_tests!(MINUSES, 1, 2);
generate_tests!(PLUSES, 1, 2);
generate_tests!(RULE, 1, 2, 3, 4);
