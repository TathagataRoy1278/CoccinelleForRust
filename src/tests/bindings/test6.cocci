@ rule32 @      
expression e1, e2, e3;
identifier i1;
@@


let force = 
(
-e2.getforce()
+e2
|
-torque*e2
+12
)
;