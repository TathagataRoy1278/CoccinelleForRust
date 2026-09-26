// Tests two expression lists in the same function call
@@
expression x;
expression_list es1, es2;
@@

f(es1, 3, es1);
+d();
