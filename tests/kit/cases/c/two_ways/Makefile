all: main small
main: main.c ways.c
	cc -DBIG -o main main.c ways.c
small: main.c ways.c
	cc -o small main.c ways.c
