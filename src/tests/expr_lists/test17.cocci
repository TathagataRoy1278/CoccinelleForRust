// Reorders one fixed argument around a captured expression list
@@
expression_list es;
@@
-f(es, 9);
+f(9, es);
