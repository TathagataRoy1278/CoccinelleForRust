// Tests replacing a method call while preserving its argument
@rule@
expression x;
@@

-object.call(x);
+object.call(x, true);
