// Tests metavariable inheritance
@r1@
expression e1;
@@

let a = e1;

@r2@
expression e2;
@@

let b = e2;

@r3@
expression r1.e1, r2.e2;
@@

-let c = e1 + e2;