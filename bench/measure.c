/* Runs a command and prints its peak resident memory in KB (ru_maxrss), from a small parent. */
#include <stdio.h>
#include <unistd.h>
#include <fcntl.h>
#include <sys/wait.h>
#include <sys/resource.h>
int main(int argc, char **argv) {
    pid_t pid = fork();
    if (pid == 0) { int fd = open("/dev/null", O_WRONLY); dup2(fd, 1); execvp(argv[1], argv + 1); _exit(127); }
    int status; struct rusage u; wait4(pid, &status, 0, &u);
    printf("%ld\n", u.ru_maxrss);
    return WEXITSTATUS(status);
}
