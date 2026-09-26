// Tests an identifier metavariable with a parameter metavariable
@rule@
parameter p;
identifier i;
@@

-fn i(p) {
+fn i(a: usize) {
}