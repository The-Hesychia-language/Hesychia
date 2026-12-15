#include <stdio.h>
int main(void){ long sz=1500, mx=200, inside=0;
 for(long py=0;py<sz;py++){ double ci=2.0*py/sz-1.0;
  for(long px=0;px<sz;px++){ double cr=2.5*px/sz-2.0, zr=0, zi=0; long k=0;
   while(k<mx && zr*zr+zi*zi<=4.0){ double t=zr*zr-zi*zi+cr; zi=2.0*zr*zi+ci; zr=t; k++; }
   if(k==mx) inside++; } }
 printf("%ld\n",inside); return 0; }
