#include <stdio.h>
#include <stdlib.h>
#include <string.h>
int main(void){ size_t cap=16,len=0; char *s=malloc(cap); char buf[32];
 for(long i=0;i<3000000;i++){ int n=snprintf(buf,sizeof buf,"item-%ld;",i);
  if(len+n+1>cap){ while(len+n+1>cap) cap*=2; s=realloc(s,cap);} memcpy(s+len,buf,n); len+=n; }
 printf("%zu\n",len); free(s); return 0; }
