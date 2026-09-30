// Tests inherited identifiers inside a conditional block
@find@
identifier f;
@@

f();

@inside@
identifier find.f;
@@

if ready {
-f();
}
