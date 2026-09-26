// Deltes the statement after a disjunction
@ rule11 @
expression x, y;
@@

(
f(x, y);
|
f(y, x);
)

-let a = x;