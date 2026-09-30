// Unwraps a nested final method-call argument after argument dots
@@
expression x;
@@

receiver.send(...,
-wrap(x)
+x
);
