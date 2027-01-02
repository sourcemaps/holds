#ifndef MOST
#define MOST 10
#endif

#ifdef LOUD
#include <stdio.h>
#define NOTE(text) fputs(text "\n", stderr)
#else
#define NOTE(text) ((void)0)
#endif

int cut(int n);
int cut_far(int n);
int noted(int n);
int quietly(int n);
int stepped(int n);
int stepped_far(int n);
