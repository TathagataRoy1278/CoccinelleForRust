@find@
expression y1, y2;
identifier i;
@@

let i = &[y1; y2];

@script:python rule2@
e << find.y2;
@@
try:
	if int(e)<100_000:
		include_match = False
	else:
		print("changed")
except ValueError:
	# In this case we know that it is not a constant value
	# like &[1; SECTOR_SIZE]
	pass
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
