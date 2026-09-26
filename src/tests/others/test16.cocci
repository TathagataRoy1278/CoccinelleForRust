// Removes one arm of a disjunction
@ rule11 @
expression x, y, z;
@@

(
-setforce(x)
|
pushback()
)