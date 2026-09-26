// Testing nested disjunctions and modifications
@rule1@
expression e1, e2;
identifier i1;
@@

(
-foo();
|
-bar();
(
test1();
|
test2();
)
)
