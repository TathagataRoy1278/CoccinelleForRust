#![allow(dead_code)]
use crate::commons::transformationtest::TransformTest;

static RULETEST: TransformTest = TransformTest { prefix: "./src/tests/others/" };

#[test]
pub fn test1() {
    assert!(RULETEST.testtransformation("test1.cocci", "test1.rs", "expected1.rs"))
}

#[test]
pub fn test18() {
    assert!(RULETEST.testtransformation("test18.cocci", "test18.rs", "expected18.rs"))
}

#[test]
pub fn test19() {
    assert!(RULETEST.testtransformation("test19.cocci", "test19.rs", "expected19.rs"))
}


#[test]
pub fn test20() {
    assert!(RULETEST.testtransformation("test20.cocci", "test20.rs", "expected20.rs"))
}

#[test]
pub fn test21() {
    assert!(RULETEST.testtransformation("test21.cocci", "test21.rs", "expected21.rs"))
}