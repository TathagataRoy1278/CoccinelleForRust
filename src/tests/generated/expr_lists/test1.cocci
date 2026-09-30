// Tests expression-list matching on a method call
@rule@
expression_list es;
@@

object.call(es);
+mark();
