// Tests metavariable inheritance with nested disjunctions
@r@
expression i,j;
@@

f
 (
(
i
|
j
)
 )

@rule1@
expression r.i,r.j;
@@

(
-j
+12
|
-i
+15
)