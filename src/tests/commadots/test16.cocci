// Tests argdots inside function argument definition list, along with normal dots inside the function definition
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
