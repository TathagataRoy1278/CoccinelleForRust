// Deletes a whole block and the next statement
@ rule32 @      
expression e1, e2, e3;
@@

-if e1<e3 { 
-    let h = e2;
-}
-let a = e3;