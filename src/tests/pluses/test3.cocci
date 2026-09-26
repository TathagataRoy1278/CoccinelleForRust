// Tests deletion of an arm of a disjunction
@ rule1 @
expression x;
@@

(
-funcall(x);
|
foobar();
)
+1;