// Tests the replacement of both arms of a disjunction
@@
expression x, y;
@@

(
-x.setSpeed(-y);
+x.setSpeed(y, false);
|
-x.setSpeed(y);
+x.setSpeed(y, true);
)
