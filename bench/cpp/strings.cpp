#include <cstdio>
#include <string>
int main(){ std::string s; for(long i=0;i<3000000;i++){ s+="item-"; s+=std::to_string(i); s+=';'; } std::printf("%zu\n",s.size()); }
