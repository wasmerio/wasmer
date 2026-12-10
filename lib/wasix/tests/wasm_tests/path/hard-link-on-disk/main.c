//#ExpectedFile: second.txt:content

// A hard link in a host directory must reach the disk. It used to exist only
// inside the running program, so the new name was gone after it exited.
// The line above checks second.txt on the host.

#include <assert.h>
#include <fcntl.h>
#include <unistd.h>

int main(void) {
  int fd = open("first.txt", O_CREAT | O_TRUNC | O_WRONLY, 0644);
  assert(fd >= 0);
  assert(write(fd, "content", 7) == 7);
  assert(close(fd) == 0);

  unlink("second.txt");  // left over from an earlier run
  assert(link("first.txt", "second.txt") == 0);
  return 0;
}
