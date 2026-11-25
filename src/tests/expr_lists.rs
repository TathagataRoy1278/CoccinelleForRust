use crate::commons::transformationtest::TransformTest;


static BINDTESTS: TransformTest = TransformTest {
    prefix: "./src/tests/expr_lists/",
};

macro_rules! generate_tests {
    ($($i:expr),*) => {
        paste::paste! {
        $(
            #[test]
            pub fn [<test$i>]()
        
         {
                assert!(BINDTESTS.testtransformation(
                    concat!("test", $i, ".cocci"),
                    concat!("test", $i, ".rs"),
                    concat!("expected", $i, ".rs")
                ));
            }
        )*
        }
    };
}

generate_tests!(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 17, 18, 19, 20); 
