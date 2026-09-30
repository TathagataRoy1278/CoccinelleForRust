// Inherits an expression into a disjunction and replaces matching method-call arguments
@find@
expression e;
@@

seed(e);

@change@
expression find.e;
@@

(
-target.left(e);
+target.left(0);
|
-target.right(e);
+target.right(0);
)
