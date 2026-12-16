#include <stdio.h>
#include <stdlib.h>
#include <stdbool.h>
int main(void){ size_t n=30000000; bool *c=calloc(n+1,1); long long count=0;
 for(size_t i=2;i<=n;i++) if(!c[i]){count++; for(size_t j=i*i;j<=n;j+=i) c[j]=true;}
 printf("%lld\n",count); free(c); return 0; }
