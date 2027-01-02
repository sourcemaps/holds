%{ /* A program makes `sums.c` from this, and says in there which line comes from where */ %}
%%
sum: NUMBER NUMBER { begin($1); $$ = add($1, $2); more(); done(); } | ITEMS { $$ = all($1); none(); }
%%
/* What's behind the last signs is the same there as here */
