#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
static int cmp(const void*a,const void*b){uint64_t x=*(const uint64_t*)a,y=*(const uint64_t*)b;return (x>y)-(x<y);}
int main(void){ size_t n=1000000; uint64_t *v=malloc(n*8), x=42;
 for(size_t i=0;i<n;i++){x=x*6364136223846793005ULL+1442695040888963407ULL;v[i]=x>>33;}
 qsort(v,n,8,cmp); printf("%llu %llu %llu\n",(unsigned long long)v[0],(unsigned long long)v[n/2],(unsigned long long)v[n-1]); return 0; }
