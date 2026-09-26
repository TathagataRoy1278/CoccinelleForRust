// Deleting first branch of a disjunction with more disjunctions afterwards
@rule1@
expression e1, e2;
identifier i1;
@@

(
-funcall();
|
foobar();
)

barfoo();

(
setforce(e1);
|
interruptmotor();
)