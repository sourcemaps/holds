# The program that `make` builds has another LIMIT than the text
CC = gcc
CFLAGS = -Wall -DLIMIT=40
debug: CFLAGS += -DDEBUG
prog: a.o b.o
	$(CC) -o $@ $^
