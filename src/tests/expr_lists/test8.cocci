// Testing expression lists with rule dependance
@r@
expression x;
expression_list es1, es2;
@@

f(es1,3, es1);

@@
expression_list r.es1;
@@

-g(es1, 2);
+g();
