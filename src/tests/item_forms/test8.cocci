// Make one named struct field public
@@
@@
-struct Record {
-    id: u32,
-    label: String,
-}
+struct Record {
+    pub id: u32,
+    label: String,
+}
