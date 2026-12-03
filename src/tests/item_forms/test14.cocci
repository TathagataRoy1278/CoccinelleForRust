// Change a named enum variant field type
@@
@@
-enum Message {
-    Data { code: u16 },
-    Stop,
-}
+enum Message {
+    Data { code: u32 },
+    Stop,
+}
