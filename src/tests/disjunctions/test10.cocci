// Tests triple nested disjunctions along with dots and modifications
@@
identifier k;
expression x;
@@
let k = x;
...
bb;
(
test;
-func(x);
...
brobar();
|
b;
...
(
-b;
|
l;
...
-c;
)
)
