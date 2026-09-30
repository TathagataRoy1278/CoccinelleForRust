// Tests narrowly scoped inherited expression replacement
@source@
expression e;
@@

source(e);

@replace@
expression source.e;
@@

-sink(e);
+sink(0);
