// Modifies an if-let construct
@@
identifier id1;
expression e2, exp_cond1;
@@
 
-  if let Some(id1) = 
  exp_cond1
+ .map(|id1|
    {
    ...
  }
+ )
- else
+ .unwrap_or_else(||
  {
    ...
-  }
+})
