#include <cstdio>
#include <cstdint>
#include <vector>
#include <algorithm>
int main(){ size_t n=1000000; std::vector<uint64_t> v; v.reserve(n); uint64_t x=42;
 for(size_t i=0;i<n;i++){x=x*6364136223846793005ULL+1442695040888963407ULL;v.push_back(x>>33);}
 std::stable_sort(v.begin(),v.end()); std::printf("%llu %llu %llu\n",(unsigned long long)v[0],(unsigned long long)v[n/2],(unsigned long long)v[n-1]); }
