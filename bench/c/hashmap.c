#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
/* Open-addressing table, linear probing, splitmix64 hash, grows at 50% load. */
typedef struct { uint64_t *k, *v; uint8_t *used; size_t cap, len; } Map;
static uint64_t h(uint64_t x){x+=0x9e3779b97f4a7c15ULL;x=(x^(x>>30))*0xbf58476d1ce4e5b9ULL;x=(x^(x>>27))*0x94d049bb133111ebULL;return x^(x>>31);}
static void put(Map*m,uint64_t k,uint64_t v);
static void grow(Map*m){Map o=*m;m->cap=o.cap?o.cap*2:16;m->len=0;m->k=malloc(m->cap*8);m->v=malloc(m->cap*8);m->used=calloc(m->cap,1);
 for(size_t i=0;i<o.cap;i++) if(o.used[i]) put(m,o.k[i],o.v[i]); free(o.k);free(o.v);free(o.used);}
static void put(Map*m,uint64_t k,uint64_t v){ if((m->len+1)*2>m->cap) grow(m);
 size_t i=h(k)&(m->cap-1); while(m->used[i]){ if(m->k[i]==k){m->v[i]=v;return;} i=(i+1)&(m->cap-1);} m->used[i]=1;m->k[i]=k;m->v[i]=v;m->len++; }
static int has(Map*m,uint64_t k){ size_t i=h(k)&(m->cap-1); while(m->used[i]){ if(m->k[i]==k) return 1; i=(i+1)&(m->cap-1);} return 0; }
int main(void){ Map m={0}; uint64_t x=42;
 for(uint64_t i=0;i<1000000;i++){ x=x*6364136223846793005ULL+1442695040888963407ULL; put(&m,(x>>33)%2000000,i); }
 uint64_t hits=0; for(uint64_t k=0;k<2000000;k++) hits+=has(&m,k);
 printf("%zu %llu\n",m.len,(unsigned long long)hits); return 0; }
