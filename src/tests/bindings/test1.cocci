// Deletes a statement using a metavariable
@ rule1 @
expression e;
@@

if velocity>80 {
    let force = 10;
-    arm.setforce(e);
}