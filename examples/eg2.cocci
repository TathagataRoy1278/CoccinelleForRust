@find@
expression y1, y2;
identifier i;
@@

-let i = &[y1; y2];
+let i = vec![y1; y2].into_boxed_slice();

@script:python r2@
y2 << find.y2;
@@

try:
  #in case y2 is a var
  y2 = int(y2)
  if y2 > 1024:
    #special keyword to reject this match
    include_match=False
except ValueError:
  pass

@replace@
identifier find.i;
@@

-f.write_all(i).unwrap()
+f.write_all(&i).unwrap()
