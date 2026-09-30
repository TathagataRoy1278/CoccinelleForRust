// Tests identifier metavariable inheritance across rules
@find@
identifier f;
@@

f();

@remove@
identifier find.f;
@@

-f();
