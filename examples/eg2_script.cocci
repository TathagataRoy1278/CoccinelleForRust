@find@
expression y1, y2;
identifier i;
@@

-let i = &[y1; y2];
+let i = vec![y1; y2].into_boxed_slice();

@script:python r2@
e << find.y2;
@@
try:
	if int(e)<100_000:
		include_match = False
	else:
		print("changed")
except:
    print("exception")


@replace@
identifier find.i;
@@

-f.write_all(i).unwrap()
+f.write_all(&i).unwrap()
