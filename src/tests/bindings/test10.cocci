// Deletes one part of a block inside one arm of a disjunction and uses metavars and also deletes the statement after the disjunction
@ rule32 @      
expression e1, e2, e3, e4;
identifier i, i1, i2;
@@  
(
if e1<e3 { 
-let i = e2;
}
|
callhelp();
)
-let i1 = e4;