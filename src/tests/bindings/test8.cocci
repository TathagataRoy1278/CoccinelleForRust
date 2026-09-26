// Deletes one part of a block inside one arm of a disjunction
@ rule32 @      
expression e1, e2, e3, e4;
identifier i;
@@  
(
if e1<e3 { 
-    let i = e2;
}
|
callhelp();
)
let a = e2;