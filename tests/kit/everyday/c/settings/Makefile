# What a function does depends on this file, too
CC = cc
DEFS = -DLOUD
CFLAGS = -O2 -Wall -Iinclude $(DEFS) -DMOST=20
CFLAGS += -include include/all.h

OBJS = src/main.o src/rules.o src/shelf.o src/fast.o

settings: $(OBJS)
	$(CC) $(CFLAGS) -o $@ $(OBJS)

src/fast.o: CFLAGS += -ffast-math -funsigned-char

%.o: %.c
	$(CC) $(CFLAGS) -c -o $@ $<

clean:
	rm -f settings $(OBJS)
