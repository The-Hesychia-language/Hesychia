#include <cstdio>
#include <cstdint>
#include <unordered_map>
int main(){ std::unordered_map<uint64_t,uint64_t> d; uint64_t x=42;
 for(uint64_t i=0;i<1000000;i++){ x=x*6364136223846793005ULL+1442695040888963407ULL; d[(x>>33)%2000000]=i; }
 uint64_t hits=0; for(uint64_t k=0;k<2000000;k++) hits+=d.count(k);
 std::printf("%zu %llu\n",d.size(),(unsigned long long)hits); }
