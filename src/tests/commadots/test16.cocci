@@
@@

fn f(&self, ... ) ->
- DevUuid
+ String
{
	...
	self.uuid
+	.simple.to_string()
}
