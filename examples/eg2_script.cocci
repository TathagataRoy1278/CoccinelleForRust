@find@
expression y1, y2;
identifier i;
@@

let i = &[y1; y2];

@script:python rule2@
e << find.y2;
@@
try:
	# print(e)
	if int(e)<10000:
		# print(e)
		include_match = False
	else:
		print("changed")
except Exception as e:
    print("exception", e)


@replace1@
expression find.y1, find.y2;
identifier find.i;
@@

-let i = &[y1; y2];
+let i = vec![y1; y2].into_boxed_slice();

@replace2@
identifier find.i;
@@

-f.write_all(i).unwrap()
+f.write_all(&i).unwrap()
