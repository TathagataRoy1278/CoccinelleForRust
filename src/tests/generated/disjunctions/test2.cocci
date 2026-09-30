// Combines argument dots and disjunction branches with insertion
@@
expression x;
@@

(
f(..., x);
+mark(x);
|
g(..., x);
+mark(x);
)
