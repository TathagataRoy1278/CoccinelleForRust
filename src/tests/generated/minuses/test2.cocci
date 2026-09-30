// Tests removal of a non-final method-call argument
@rule@
expression x;
@@

object.call(1,
-x
);
