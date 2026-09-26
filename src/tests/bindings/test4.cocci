// Uses disjunctions. If the first branch matches, then it deletes everything inside the if block. Else it deltes the statement. After that, it deltes the statement after the disjunction.
@ rule32 @      
expression e1, e2, e3;
identifier i1;
@@

(
if e1<e3 {
(
-let jj = e2;
|
-let h = 8;
)
}
|
-let b = e3;
)

-let a = e3;