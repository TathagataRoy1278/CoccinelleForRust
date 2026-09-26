// Tests argument replacement inside a macro
@@
expression c, d;
@@
mac!(
-c,
+12,
d);