// Uses an inherited expression inside a conditional block with dots
@find@
expression e;
@@

source(e);

@change@
expression find.e;
@@

if ready {
...
-sink(e);
+sink(0);
...
}
