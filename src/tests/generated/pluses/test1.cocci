// Tests adding a statement after a matched method call
@rule1@
expression x;
@@

object.call(x);
+d();
