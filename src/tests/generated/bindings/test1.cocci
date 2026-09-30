// Tests replacement of a matched call inside a block
@rule@
@@

if cond {
-old();
+new();
...
}
