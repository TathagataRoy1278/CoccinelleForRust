// Deletes only one part of a expression
@ rule1 @
expression e1, e2;
@@

-e1 && 
 ( e2 > 2) && e2;