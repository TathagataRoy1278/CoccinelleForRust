// Tests argdots in between and starting of arg list as well as adding a statement after the function call
@@
expression a, b;
@@

f(..., b, a,..., n);
+k();
