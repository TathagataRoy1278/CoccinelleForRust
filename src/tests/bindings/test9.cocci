// Deletes one part of a block inside one arm of a disjunction and uses identifier metavariables
@ rule32 @      
expression e1, e2, e3, e4;
identifier i, i1, i2;
@@  
(
if e1<e3 { 
-    let i = e2;
}
|
callhelp();
)
let (i1, i2) = e4;