// Tests an identifier metavariable with a parameter metavariable
@rule@
parameter p1, p2;
identifier i;
@@

-fn i(p1, p2) {
+fn i(p2, a: usize) {
}