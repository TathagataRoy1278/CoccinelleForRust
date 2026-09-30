// Inherits a captured argument list across rules into a method call
@find@
expression_list es;
@@

source(es);

@change@
expression_list find.es;
@@

-target.call(es);
+target.call();
