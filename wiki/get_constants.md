# Goal

The goal of get_constants.rs is to scan a semantic patch to find the
important words, and then to construct a formula that detects whether the
important words occur in a Rust file.

# Formulas

The formulas are defined using the type `Combine`.  This type implements
the standard boolean operators: true, false, and, or, and not.  The atomic
elements are strings that are borrowed from the source program.  Due to the
borrowing of these strings, the `Combine` type is parameterized by a
lifetime, `'a`.

The arguments of `and`, `or`, and `not` are boxed, due to being recursive
references.  While in Coccinelle for C the arguments of `and` and `or` are
lists, here they are sets, to take advantage of the fact that there is no
need to record duplicate arguments.

The `use` following the definition of `Combine` is apparently necessary to
make the type constructors visible to the rest of the code.

```
Question: Should the code use `String` or `str`?  There is no need for
these strings to change size, for example.
```

# `false_on_top_err`

I wanted to make a top-level definition of a string, because the string is
quite long.  It seems that `static` is the keyword for definiing a constant.

```
Question: Would the string be usable if it were not borrowed?
```

# `str_concat_fn`

This function takes as the first argument a set of objects, and as the
second argument a function that can convert each of these objects to a
string.  The third argument is then another string that should be placed in
between the strings derived from the elements of the list.  The result is a
string.

The first argument is a set of objects.  The processing of them creates a
vector, as that is what offers a `join` method.

```
Questions:

What does dyn mean in the type of the second argument?

Since the type T is typically not a string, the function likely creates a
new string, so the String return type seems reasonable.  But maybe
returning a &String would be better?

What about the String return type of the function?  Since we are creating
new strings in the function, perhaps that is fine?

In the argument to `map`, is `x` needed?
```

# dep2c

This takes a `Combine` as input and converts it to a string.  Since we are
creating a new string, we just return String.  A lifetime argument is
needed, because `Combine` requires this.

# `interpret_grep`

Grep only does `or`, so here the goal is just to collect all of the words
that appear at least once in the formula.  Somehow, negation is not
expected.

The function takes as argument a flag (`strict`) and a formula (`x`) and
produces either `None`, if there are no constraints, or a set of
constraints.  The constraints are just strings that have been borrowed from
the semantic patch.

The goal is to iterate over the formula and insert each encountered element
in to a collected set, called `collected`.  Because we need a recursive
function and recursive functions can't refer to local variables, we have to
give `collected` as an argument to this function (called `rec` because
`loop` is a keyword), as well as all of the other necessary information.

If we encounter an `Elem`, then we just insert it into the result set,
relying on the set infrastructure to avoid duplicates.  If we encounter an
`And or `Or`, then we iterate over each of the elements and recursively
process them.  If we encounter `True` or `False`, then we fail if these are
unexpected, or insert the corresponding strings into the set.

Finally, if the input is `True`, we return `None`.  If it is `False`, we
give an error, if `False` is not expected (this case seems to be covered
already by `rec`, though).  If it is anything else, we create a set that we
can pass to `rec` with the falg and the formula to collect the strings
appearing in the formula.

```
Question: The nested function with all the extra arguments seems pretty
ugly, but I guess is inevitable.
```

# `max_cnf`

Our goal is going to be to convert a formula to its CNF form.  If the
original formula is too big, the CNF will likely explode.  So we have a
constant that limits the size of the formula to which the CNF
transformation is applied.

# `opt_union_set`

Our CNF is expressed as a set of sets.  This is why we are using
`BTreeSet`s; we can't have a `HashSet` of `HashSet`s because we don't have
a hash function for `HashSet`s.

```
Question: Maybe a `BTreeSet` of `HashSet`s?
```

Ultimately, we will be accumulating a set.  Thus, at some point in the
computation, one set is expected to be longer than the other one.  We want
to take their union by adding the elements of the shorter one, one by one
into the longer one.  We first check whether an element of shorter set is a
subset of any element of the longer one.  If so, we do nothing.  If not,
then we add the shorter set to the longer one.

```
Question: In the argument to `any` is `y` needed??
```

# `mk_false`

This makes a `BTreeSet` from an empty `BTreeSet`.

# cnf

## Elem case

In this case, we make an empty `BTreeSet`, add the string to this set, then
make another `BTreeSet` with a type indicating that it should be a nested
`BTreeSet`, and finally add the first set as an element of the second one.

```
Question: Intuitively, it should be possible to do this with one line of
code, starting with e.g., a list containing only the string and wrapping
two layers of BTreeSet constructors around it.
```

The result is an `Ok` so that we can allow for failure, if the formula is
too complex.

## Not case

Not expected.

## And case

We first remove the box around the set of elements and verify that the set
is not empty.

We then create an empty `BTreeSet` and add the CNF of each element of the
input to that set.

The result is again wrapped in `Ok`.

## Or case

After unboxing, we collect a vector of the CNFs of the arguments to `or`.

We then collect the ones that have a length of 0 or 1 (why?) and then count
them.

If there are more than the cutoff, then we return `Err`.

If there are are no elements at all in `ors`, then we return our set
representation of false.

Otherwise, we are in the more complicated case.

We first extract the first element (recall that `ors`is a vector, not a
set, so there exists a first element), using `swap_remove`, so that the
operation can be done in place.  We then clone this first element.  
