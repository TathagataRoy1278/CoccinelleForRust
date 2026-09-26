// Tests removal of whole if statement
@rule1@
expression e1, e2, e3, e4;
identifier i1;
@@

-if e1 > e2 {
-e3
-}