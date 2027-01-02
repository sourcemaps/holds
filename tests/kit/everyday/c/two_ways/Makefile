# The same files twice: one program for everybody, and one that says what it does
CFLAGS = -Wall -O1
ALL = src/main.c src/sums.c src/hooks.c
all: sums sums-loud
sums: $(ALL) src/sums.h
	$(CC) $(CFLAGS) -o $@ $(ALL)
sums-loud: $(ALL) src/mine.c src/sums.h
	$(CC) $(CFLAGS) -DLOUD -DMOST=100 -o $@ $(ALL) src/mine.c
