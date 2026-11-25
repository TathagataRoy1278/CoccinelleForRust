// Rewrites a list-bearing call nested as an outer argument
@@
expression_list es;
@@
-outer(inner(es, 9), flag);
+outer(inner(es, 10), flag);
