// Tests argdots inside macros
@@
identifier pool;
@@

- let mut pool =
+ let mut lock =
     get_mut_pool!(...);
