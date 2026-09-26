// Tests the matching of some metavars in a disjunction. The file is not transformed
@ rule11 @
expression i, x, y, z;
@@

(
&i
|
x + y
|
z
)