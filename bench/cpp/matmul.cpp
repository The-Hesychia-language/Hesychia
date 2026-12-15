#include <cstdio>
#include <vector>
int main(){ size_t n=400; std::vector<double> a(n*n),b(n*n),c(n*n,0.0);
 for(size_t i=0;i<n*n;i++){a[i]=(i%7)*0.5;b[i]=(i%5)*0.25;}
 for(size_t i=0;i<n;i++)for(size_t k=0;k<n;k++){double aik=a[i*n+k];for(size_t j=0;j<n;j++)c[i*n+j]+=aik*b[k*n+j];}
 double t=0; for(double x:c) t+=x; std::printf("%.1f\n",t); }
