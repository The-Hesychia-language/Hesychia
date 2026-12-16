#include <cstdio>
#include <vector>
int main(){ size_t n=30000000; std::vector<bool> c(n+1,false); long long count=0;
 for(size_t i=2;i<=n;i++) if(!c[i]){count++; for(size_t j=i*i;j<=n;j+=i) c[j]=true;}
 std::printf("%lld\n",count); }
