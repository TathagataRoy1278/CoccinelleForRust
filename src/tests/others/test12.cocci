// Tests the matching of some metavars in a disjunction. The file is not transformed
@ rule11 @
expression x, y;
@@

(
&y
|
x
)